# Plan 82: step 14, the mod loader (written 2026-12-27, asked by the user; nothing built yet)

Goal, unchanged: a mod can change the whole game, as with tModLoader (`PLATFORM_ARCHITECTURE.md` §10). tModLoader's own mods do not run; their
translator is a separate project after this step (§13, decision 8). With no mods the game stays vanilla (`VALIDATION_RULES.md`).

**Where this plan and §10 differ, this plan holds.** §10 was written for the old Rust code.

## What changed since §10

| §10 says | Now |
|---|---|
| Step 0b prepared the hooks (`plans/62`) | Removed in the clean-up of 2026-12-25: nothing called them. To be made anew |
| Hooks are written into the ported modules | The rules are in `trs_game/src/state/`, written by the translator and never edited by hand. Hooks come from translator rules |
| Defaults are data tables | Items: yes (`terraria_rs`). NPCs and projectiles: translated code (`set_defaults`) |
| Baked first, WASM second | WASM by default, baked by choice (decision 7, 2026-12-21). The packaged game has no compiler, so its players can only use WASM |
| Gate: `mybase` hash unchanged | No hashes. The scripted comparisons (`tools/game-calls.sh`, `play-ticks.sh`, `pair-check.sh`, captures) with no mods, before and after |
| Mods only emit commands | Open, see "How a mod reaches the game" |

## What the code offers (measured 2026-12-27)

- **Hook points are few.** `NPC.AI`, `Projectile.AI`, `ApplyEquipFunctional`, `UpdateArmorSets`, `SpawnNPC`, `SetupRecipes` and the drop database's
  `Populate` have one caller each, `SetupShop`, `UpdateBuffs` and `UpdateBiomes` two. A hook at the start and end of the method itself catches every caller.
- **The way to put them in exists:** `tools/worldgen-translate/NetSource.cs` rewrites places in vanilla's text before it is translated and stops when a
  rule no longer fits. The mod hooks get their own file of such rules.
- **The game's content numbers are fields** (`g.item_id.count` and so on, 8 of them, about 236 uses) set at the start, before the arrays that
  use them. Setting them higher makes the arrays larger by itself.
- **The client's are constants:** about 18 (`ITEM_COUNT`, `NPC_TYPE_COUNT`, `TILE_COUNT`, ...) in `trs_client`, `trs_present`, `trs_ui`, `trs_world`.
- **The client is another program** than the game and has its own item table, recipes and sets. A change made by a mod must reach both.
- **Ready:** passes of the world generator by name (tested), interface layers, player draw layers, screens, sounds and music by name, gamepad pages.
- **Network:** numbers have room (16 bits; one byte only for prefix, hair, hair dye, moon, invasion), a mod's data can follow a message, abilities by
  name in the greeting. The comparison of mod lists is not built.
- **Art is found by path** (`Images/Item_1`): replacing it or adding a name is one place, `trs_assets`/`content.rs`.
- **Tools on this machine:** the `wasm32-unknown-unknown` target is installed and `wasmtime` 49.0.3 is in cargo's cache. Whether all it needs is
  there too is seen in 14-0; anything to download is asked first.

## Design

**One mod, two halves.** The game's half (rules, content) runs in the host, the client's half (drawing, interface, settings) in the client. Both are in one
package: a folder in `mods/` with `mod.toml` (name, version, needs), the code, art, sounds and texts.

**The game tells the client.** After loading, the game sends the tables that differ from vanilla (items, recipes, sets, names, numbers of the new content) over
the link, once. So there is one source, and the optional 14h (players without the server's mods) later uses the same message.

**Loading, in this order:** find mods, sort by need; vanilla's start; each mod registers its content; numbers and arrays grow; mods change anything;
recipes and drops; freeze. After that nothing changes during play.

**Hooks.** Per hook a list by kind, made at the freeze. `pre` may say "not vanilla's", `post` runs after. With no mods a hook costs one question.
Names and order as in tModLoader (`ModItem`, `GlobalNPC`, `PreAI`, `AI`, `PostAI`), so the later translator stays mechanical.

**How a mod reaches the game (settled by 14-0's numbers).** §10 wants copies in, commands out. tModLoader's shape needs answers at once: `NewProjectile`
returns the slot, `Main.rand` is drawn in order, a tile is read in the middle of the AI. The state belongs to one thread, so a call back into the game is
safe. Proposal: the NPC or projectile itself is copied in and out, the rest are calls. 14-0 measures both.

**NPC and projectile numbers:** a mod changes them after vanilla's `SetDefaults` has run (a `post` hook that holds plain data), so no table is needed.

**Saves.** Vanilla's files stay readable without mods: only vanilla's numbers and counts go into them (the world file stores lists as long as the
number of kinds). What is a mod's goes into a file beside it, by `mod:name`. When the mod is missing, its things are kept there and come back with it.

**Errors.** A WASM mod that fails or runs too long is switched off with a message; a baked one ends the game with the mod's name.

**The four levels** stay: data, hooks, whole systems replaced (baked only), patches to the engine (the source, or a translator rule).

## Sub-steps

Lines are rough. Each ends with a test mod that does what is written there, and with the no-mods comparison. Stop and report after each.

| Step | What | Lines | Done when |
|---|---|---|---|
| **14-0** | **Trial.** A rule file for hooks; `PreAI`/`PostAI` of NPCs; one test AI baked and in WASM, with copies and with calls | 400-600 | the table below is filled and the way is chosen |
| **14a** | Registry, loading order, `mods/` with its list, load report, growing the content numbers (client's constants too), tables to the client, files beside the saves | 1,200-1,700 | an empty mod changes nothing; a new item without code is seen, carried, saved, and survives a start without the mod |
| **14b** | Data: numbers of items, NPCs, projectiles; recipes, drops, shops, sets, texts | 600-900 | a mod changes one of each without code |
| **14c-1** | Items, projectiles, buffs with code; art and sounds by path, replacing vanilla's too | 1,000-1,400 | a new weapon with its own shot, buff and picture |
| **14c-2** | NPCs: AI, drawing, hits, death, drops, spawning, shops, bestiary; bosses and events with their "beaten" marks | 900-1,300 | a new enemy, a boss and a townsperson; one vanilla AI replaced |
| **14c-3** | Tiles, walls, furniture, tile entities, biomes; equipment, set bonuses, damage classes, prefixes, mounts, player data | 1,200-1,700 | a new ore from the generator to the armour set |
| **14d** | Whole systems replaced: spawning, music, an interface layer, a draw layer, a generator pass; the engine's own interface for baked mods | 600-900 | a mod replaces each of the five |
| **14e** | Settings, keys, chat commands, own windows, skies and shaders; the mods page in the menu | 1,000-1,500 | a mod with a settings page, a key and a sky shader |
| **14f** | Multiplayer: compare lists, agree on numbers by name, a mod's own messages and data | 500-800 | two games with the mods play together; a player with another list is told what is missing |
| **14g** | WASM finished: limits, cache, a template to start a mod; the check of a set of mods without a window (quick part) | 700-1,000 | baked and WASM give the same ticks; a broken set is reported before the game opens |
| **14i** | Gate: a heavy load, the comparisons, both packages, the guide for mod writers | 300-500 | see below |
| 14h | Optional (user, 2026-12-24): players join without the server's mods. Only when asked | 2,000-3,000 | as in `PLATFORM_ARCHITECTURE.md` §10 |

Without 14h: **8,400 to 12,300 lines**. WASM is not left to the end: from 14c on every hook is made for both kinds. The deep part of the check of mod
sets (each mod alone against all together) and the translator come after this step.

**Time (Claude's, a guess):** one to two working days, 14-0 about an hour. Basis: step 13 was of the same kind and took from 9:21 to 17:04 on
2026-12-25, pauses included; every change of a rule needs a new build of `trs_game` (about 4 minutes).

**Order:** 14-0, 14a and 14b come first, in this order. After 14c-1 the others can change places; 14f and 14g need 14c, 14i is last.

## 14-0 in detail

1. `ModSource.cs` beside `NetSource.cs`: a rule at the start and end of `NPC.AI`. `run-state.sh`; only `npc.rs` may differ.
2. `trs_game/src/mods.rs`: the list by kind, empty by default.
3. The same AI (a walker that reads tiles, draws random numbers and shoots) baked, in WASM with copies, in WASM with calls.
4. Measure with the crowds of plan 77 (`trs_host --ticks 900 --crowd NPCS,SHOTS`), three runs each:

| | 200 NPCs | 200 NPCs, 1,000 shots |
|---|---|---|
| Today (plan 77: 0.69 ms / 11.82 ms) | | |
| Hooks in, no mods | | |
| All 200 with the baked AI | | |
| WASM, copies | | |
| WASM, calls | | |

**Go on when** hooks without mods cost no more than the difference between two equal runs, and 200 NPCs in WASM stay under 2 ms a tick. **Otherwise** stop
and choose with the user: fewer hooks, larger portions per call, or baked first.

## Heavy mods

The user's goal is speed with mods like Calamity. Today 200 NPCs with 1,000 shots take 11.8 ms for the tick and 5.1 ms for packing: 16.9 of the 16.7 ms there
are, before any mod's code. So 14i measures that scene with modded kinds and names each mod's share. The two known costs, the search for hits and the packing, get
their own step if the gate fails. AI stays on one thread: it is not the cost (plan 77).

## Risks

- **Loops over all kinds.** Vanilla picks at random among "all items" in places; with more kinds the same input gives other results. Without mods nothing changes;
  with mods it is expected. 14a lists those places.
- **Tests on numbers.** About 8,000 comparisons with a kind's number stay as they are: new kinds pass them by. What vanilla gives by range (`type >= 0 && type < N`) is found by 14a.
- **The one-byte numbers** (prefix, hair, hair dye, moon, invasion): state, message and file have to grow together, in 14c-3.
- **The client's pictures by kind** (`trs_present`, 72,000 lines) know vanilla's cases only. A new kind gets vanilla's general way, or its own hook.
- **New translator output** touches every rule. Hooks are added in groups, one build and one comparison for each group.

## To decide by the user

1. **Numbers of the link.** Step 14 needs new message kinds, a larger snapshot and new values kept by the client. Proposal: one yes for the whole step, each listed here.
2. **Missing mod.** Proposal: the world opens after a warning, the mod's things are kept beside the save and come back with the mod.
3. **Patches to the engine (level 4)** need the source and a build of one's own. Proposal: leave it at that, no tool for it now.
