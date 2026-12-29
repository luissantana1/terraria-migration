# Plan 84: what the mod translator still leaves out

Measured on Calamity 2.2.4 (2026-12-28) by comparing its C# with what came out. The translator is `mod-translator/` (a repository of its own);
most stages need places in the port too, so they are planned here.

**How each stage goes:** build a part, test it, compare it with a tiny mod of our own (C# through the translator, then the game asked for each
result), part after part. Then all of Calamity once, a short run in the game, fix what that shows, one last test with everything, a local commit,
a report. The user starts each stage.

| Stage | What | State |
|---|---|---|
| 1 | Biomes that code decides, mounts, words (prefixes), townspeople, shops, buttons in talks | built and checked 2026-12-29; the user still has to play it |
| 2 | Bosses' damage reduction, Rage and Adrenaline, dodges; drops that ask code (first kills) | |
| 3 | Vanilla's bosses in Revengeance and Death (77 `VanillaAIOverride` classes) | |
| 4 | World generation: Abyss, Sunken Sea, Crags, laboratories, ores (26 steps) | |
| 5 | Weapons and upgrades whose code is refused (`Shoot`, `CanUseItem`, `UseItem`, `Colliding`), right clicks, `placeStyle`, tiles, changes to vanilla's items and creatures, multiplayer | |
| 6 | Drawing of its own (`PreDraw`), trails, particles, shaders, windows, music | |

## Stage 1

**In the port**
- `[[biome]] code = true`: the mod's code says who is in it (`player_around(p)`, once a second for each player, with `tiles_around(kind)` and `set_biome`).
- `[[mount]]` without `like`: all of vanilla's numbers of a mount, eight pictures, and `mount_NAME_tick`, `_frame`, `_ability`, `_on`, `_off`.
- `[[prefix]]`: `for` also takes `"weapon"` and a kind of damage of a mod; words now come by themselves on what they are for; `never`; `prefix_NAME_equip`.
- `[[npc]] attack = { … }`: how a townsperson fights. `[[sell]] asks = N`: `npc_NAME_sells(npc, N)` decides.

**In the translator:** `src/Land.cs`, `rt/src/land.rs`, `shape/Land.cs`.

**Tiny mod:** `mod-translator/test/LandTest`; `rust/crates/trs_game/tests/mods_land.rs` asks the game for what the C# says (`TRS_LAND` = the folder with the
translated mod). It found two mistakes in the port that the build did not: how a townsperson fights never arrived, and words for a mod's kind of
damage were not on the list that is really drawn from.

**Left for later:** happiness of townspeople (their own likes), what a `GlobalNPC` changes at vanilla's townspeople (talk, buttons, names); things put
between vanilla's in a shop stand behind them; a biome's music, water and background (stage 6); mounts that keep data of their own (`_mountSpecificData`:
Calamity's Exo Tank rides, but does not shoot) or draw themselves (stage 6).

**Result (Calamity 2.2.4, 2026-12-29):** 20 biomes, 10 mounts, 21 words, 6 townspeople, 138 things that are sold; from scratch in 277 s, 180 s with what the first try
had refused already known; the port's check finds the same 3 mistakes as before the stage. Seen in the game: six mounts ridden, talk, help and shop of two
townspeople, a reforged rogue weapon, and a world without mods as before. Not seen in the game: Calamity's biomes at work (only the tiny mod's), and
townspeople moving in or fighting. The run also showed that the sheets of 37 creatures that move like one of vanilla were cut by that one's number of
pictures; fixed. Seen in passing, not part of this: item icons in a mod's chat line (`[i:…]`) show the item's name.
