# Handoff: project state (2026-12-31)

## Start here

**Where it stands.** The port is a native Rust and Vulkan program without C#. Steps 1 to 15b, 13 (network), 12 (threads), visual parity (plan 80), menus (plan 81), the mod
loader (step 14, plan 82) and the mod translator's six stages (plan 84) are **built and checked by scripts**; most of it still waits for the user to play it. No step is
half done.

**Townspeople of mods in old worlds (2026-12-29):** they move into a free house there (`trs_game/tests/mods_arrive.rs`: Magic Storage's Automaton, Calamity's five). Calamity's Bandit never
came, in no world, because the condition looks into the piggy bank: mods now reach the four banks (`in_bank`, `banked`; item numbers from 100,000 on); `made` is 9. Open: at the start one step of
Calamity stops ("a List that is null", its list of minibosses with a life bar).

**The last thing done:** **Magic Storage and Calamity's own windows** (2026-12-31, asked for by the user; not yet played): Magic Storage is translated in both ways at once (its things as data and Rust,
its windows and stores whole): storing, crafting, saving and taking out work (`mods_storage.rs`). Calamity's windows and gauges are drawn, tiles that keep something (`TileEntity`) are known, its Codebreaker takes
its parts. `made` is 22: **mods must be translated again.** What is left out: end of plan 84.

**Before it:** **after plan 90, B and C** (2026-12-31, asked for by the user; not yet played): the window mods (Cheat Sheet, Recipe Browser, Point Shop) are real Rust now instead of being run step by step, two and a half
times as fast; `made` is 21: **mods must be translated again.** The card's time is measured by part (end of plan 90), and from that: the filter of
moving water runs only with water in view, and the sky is drawn only where the ground leaves it free (`sky_box.rs`). The user keeps two others for later: smoother entering of worlds (A) and a faster
start with mods (D).

**Before it:** **plan 90, the end** (2026-12-31, asked for by the user; not yet played): the launcher asks for memory in large pages (120 MB less in each program; other memory managers were slower), and releases
can be tuned by recorded scenes: `TUNED=1 tools/build-appimage.sh` (a tick 8 to 14 % shorter). No new AppImage was made. Plan 90 is done; nothing follows by itself.

**Before it:** **plan 90, second part** (2026-12-31, asked for by the user; not yet played): shots go only to creatures near them, Calamity's lists are found at once, mods ask less: 8.8 to 7.7 ms a tick
with 200 creatures and 200 shots. Keeping finished ground (2) was measured and is not worth it. `made` is 20: **mods must be translated again.**

**Before it:** **plan 90, first part** (2026-12-31, asked for by the user; not yet played): the window takes 438 instead of 2,613 MB with Calamity (the letters lay in memory twice), lit blocks are cut
by the graphics card (1 ms less a frame), and dust and gore fall on ground that was dug, built or reached later.

**Before it:** **plan 89** (2026-12-30, asked for by the user): measured where the time goes in fights with the most enemies. Most to gain: Cheat Sheet and Recipe Browser (2.3 of 10.4 ms with
closed windows, and the spikes). The clean-up and the look-ups of the interpreted mods are built since (2026-12-31, `made` 19): 10.4 to 9.5 ms, the slowest 1 % 15.5 to 10.6; mods must be translated again; next there: shots against creatures near them.

**Before it:** **plan 88** (2026-12-30, asked for by the user; not yet played): mods aim as in vanilla, look along a line last, and boss fights can be measured (`--boss`). The boss fights showed two
faults of the translator, fixed: long names of pictures switched off Calamity's drawing, and what a maker writes into a new shot was lost (the Devourer of Gods' second phase, stealth strikes). `made` is 18: **mods must be
translated again.**

**Before it:** **Calamity's failing functions** (2026-12-30, asked for by the user; not yet played): fixed in the translator and the loader, the mod's code untouched; none is
switched off any more in the stress run; end of plan 84.

**Before it:** **performance with heavy mods, rounds 1 and 2** (2026-12-30, asked for by the user; not yet played): mods read values together and keep them, are built for speed, and a call into
one costs less; then the four fixes of round 2 (entering a world, calls for each shot, homing shots, packing). 200 NPCs and 1,000 shots: 48 ms a tick, then 37, now 34; a usual fight 9.0 to 7.3; plan 87 has the numbers and
what is left. **Next: plan further optimizations for the engine and for translated mods with the user.** Installed mods gain only when they are translated again.

**Before it:** **Quality of Life, second round** (2026-12-30, asked for by the user; not yet played): one card for each option with a "Settings" button, the vein key among the controls,
three options for Journey worlds (all items, summon NPCs, summon enemies), smooth figures in the list of characters; plan 85.

**Before it:** the **character creation** (2026-12-30, reported by the user; not yet played): colour and pitch bars, smooth style figures, hair styles loaded beforehand, tips; plan 80, last section.

**Before it:** **Quality of Life** (2026-12-30, asked for by the user; not yet played): a page in the settings with eleven options, all off at first (the last: Hotbar Swap); plan 85 says what each does and how
it is built. The AppImage is older than this.

**Before it:** **Cheat Sheet** works (2026-12-30): its bar of buttons (key K), item, creature and recipe browsers, clear, extra accessories, vacuum, butcher, teleports, spawn rate, minions,
light hack, god mode and its settings, clicked through by script (`tools/capture/mods-cheats.script`); the user still has to play it. Mods with a window class of their own run whole now too
(`AsWhole`). New for such mods: hooks for spawning, being hurt, what is worn and what an NPC leaves; files and JSON kept with the character; a light for every place (`light` in `Show`).
Not done: its paint tools (the button opens their window, but they change no tile) with their online sharing, and its multiplayer part.

**Cheat Sheet's search, and what Calamity gives (2026-12-30, not yet played by the user):** typing in the search box took 1 to 5 seconds a letter and takes 0.02 to 0.07 now
(`kit/Core.cs`: things were taken out of a list one at a time). Calamity: a new character has the starter bag; bags, crates and boss bags open; its changes of vanilla's bags and bosses,
potions of bosses, 112 more recipes; the Sulphurous Sea and the four layers of the Abyss are known. The translator goes through what says what falls step by step (`mod-translator/src/Loot.cs`);
the game got `from`, `one_of`, `least_one`, `coins_of`, `[[start]]` and `[[potion]]` in `drops.toml` (`docs/MODS.md`) and the hook `world_drops`. Check: `trs_game/tests/mods_loot.rs` with Calamity,
`mods_full.rs` with our own mod. `made` is 13: installed mods have to be translated again.

**The rest of Calamity's drops and recipes (2026-12-30, on the user's "finish those first"; not yet played):** what falls or is made only in worlds with a secret seed; at least one weapon of a boss's
list always falls (`least_one`, `one_of` for creatures; the rule `LeastOne` in `tools/worldgen-translate/ModHooks.cs`); Ancient Bone Dust from skeletons, the Bucket Zombie's drops (`all_of`), drops for
every creature (hidden in the bestiary); recipes beside Shimmer (the bit `STATION_FLAG_SHIMMER` in the snapshot, no new version), of any food, for each of a list (Blood Orb potions, tombstones, cooked fish), and
31 changes of vanilla's recipes (`[[change]]`, `Step` in `mods/content.rs`); 37 things Shimmer turns into others.

**The crafting window and icon texts (2026-12-30, found by the user; not yet played):** the window with the search box leads back to the list now (its hammer, Escape), has its search, categories and
panel, and the icons that said nothing have their texts; plan 81, last section, lists what was not seen. The AppImage is older than this and than the character creation fixes. The same day: the Cobwhip has its tooltip, the crafting
grid no longer covers a shop, and vanilla's two difficulty menus were checked and work (plan 81, last section).

**Shop, difficulty, chest lids (2026-12-30, found by the user; not yet played):** the shop closes with Escape and distance, the inventory follows the world's difficulty (Calamity's selector), chests
open and close their lids; plan 81, last section.

**What Calamity still leaves out:** in two treasure bags of the Abyss each thing of a choice falls by itself (as often); what differs on one day of the year. Then tooltips (185), `ModSceneEffect` (music, 56), the mod's life bars (57), right click on its furniture (about 115),
`SaveData`/`LoadData` (38), tile entities (23), and 47 recipes that should have to be learned.

**Before that:** mods whose windows are made of the game's own window parts (`Terraria.UI`) work, first **Recipe Browser** (2026-12-29): all its pages, search, tooltips,
favourites, craft paths, creatures' drops, its 3 keys and 5 settings (clicked through by script; the user still has to play it). They are run whole as Point Shop is; the parts are our own
writing (`mod-translator/kit/Vanilla.cs`), and what they ask of the game comes from `trs_game/src/mods/facts.rs`. The host now reads the sizes of vanilla's pictures and letters itself
(`mods/show.rs`, `know_sizes`), so mods' windows measure as the game does. Its open window costs about 8 ms a tick alone, and its filter for nearby chests stops the game for about a second when it is chosen. Not done: its multiplayer part (favourites of others), and windows of mods that also have items or tiles
(Magic Storage, Calamity), which are still taken over piece by piece.

**Before that:** Point Shop works (2026-12-29): coins from enemies, points, the shop window, buying, search, the points display. Mods built on the library SilkyUI
are run whole by a small machine in their `mod.wasm`, with our own writing of the library (`mod-translator/README.md`, "Mods built on a window library"). The game draws more
for it: round boxes, letters, items and clips of a mod, typing, the wheel, hints. The branch `dyes-chopping-mods-menu` is merged: dyes over the whole sheet, trees and walls do not swell when hit, the menu reads mods aside, and a mod
"translated in part" says what it lacks. The release files are older than this.

**What could come next, each only when the user says so:**
- what the user finds while playing (this has been most of the work lately);
- what Calamity still lacks: Moon Lord and some flying and worm enemies in Revengeance, shaders, the mod's own windows and life bars, music and scenes, changed tooltips,
  the jungle temple, Giant Hive tree, astral meteor and hardmode ores, tile entities in buildings, happiness (`mod-translator/README.md`, "What it knows, and what not");
- baked mods (`plans/83-baked-mods.md`, planned anew 2026-12-31, waits for the user's answers); mods that run on the server only (14h, optional);
- the Windows package is of 2026-12-27 and has none of the later changes (`tools/build-windows.sh`).

**One repository, public.** The mod translator lies in `mod-translator/`, with its own `CLAUDE.md` (until 2026-12-29 a private repository of its own beside this one; texts and
plans that say `../mod-translator` mean this folder). Another computer: `MACHINE_REPLICATION_GUIDE.md`
(`tools/from-steam.sh` makes the decompiled original and the tables from the owner's Steam copy, 1.4.5.8; nothing has to be carried over).

**How the user wants the work done:**
- Same input, same gameplay and look as vanilla, unless they decided the difference (`VALIDATION_RULES.md`).
- Work in rounds: one read, one change, one build, one check for a whole group of small things. Compile often, one short smoke run per step, one full check at the end.
  Long rounds of checks for single small differences have cost hours and annoyed them.
- Large steps are cut into parts with a table in a plan; stop and report after each, unless they said to go through.
- When they report something, look at their own copy first (`dist/Terraria-port-data`: read only) before explaining.
- Mods come out of the translator, never as replacements written by hand.
- Plain words in reports; say what was not checked. It is a hobby project: work cheaply.

**Never:** push, or replace files of a release, without their yes each time; put anything of the original or of other people's mods in a repository or a public place; write the
real saves (`~/.local/share/Terraria`), `~/.cache/ref-sandbox-1` or `dist/Terraria-port-data`; stop a program you did not start; rebuild the AppImage while it runs. More under
"Rules a new agent must keep" at the end.

**Commands used most** (in `rust/`, from `rust/`; put long ones in `systemd-run --user --scope -q -p MemoryMax=8G nice`: several linkers at once have filled 16 GB):
- quick look: `cargo check -p trs_game -p trs_client --features trs_game/wasm`
- the game: `cargo build --release -j 6 -p trs_setup -p trs_client -p trs_game --bins --features trs_client/audio`
- tests of mods: `cargo test -p trs_game --features wasm --lib --test mods_items --test mods_wasm --test mods_same --test mods_whole`; `mods_land` and `mods_full` also want
  `TRS_LAND=<..>/mod-translator/work/test/Mods TRS_FULL=<..>/mod-translator/work/test/full` after `mod-translator/test/run.sh`
- in the real menus, by script and without a window: `tools/new-world-check.sh SCRIPT OUT` (`MODS=folder MODDED=1` with mods); in a world: `tools/capture-port.sh arena OUT`
- packages: `NOBUILD=1 tools/build-appimage.sh`, then `mod-translator/pack.sh` for the zip with the translator. The public release `beta-2026-12-26` holds both

**What follows is the record of the earlier steps, newest first at the top; where it says "next" or "under way", this section is right.**

---

# The record (as of 2026-12-25)

Read this first, then `CLAUDE.md`, `VALIDATION_RULES.md`, `PLATFORM_ARCHITECTURE.md` §11 and plan 72
(`plans/72-step-10-native-client-and-gameplay.md`, from "10b plan refresh" to the end). Step 10b is under way: 10b-0, 3, 4, 6, 7, 8 and 9 are
closed, and so are 10b-10, 10b-11, 10b-12, 10b-13 and 10b-5: **every sub-step of 10b is done, and the 10b gate ran on 2026-12-25 (plan 75, "10b gate result"); 15b-12 (the C# removed) is done too (plan 75, "15b-12 status"): **step 15b is closed; step 13 (network) is under way: `plans/76-step-13-network.md`; 13-1 (server and client mode), 13-2 (the messages) and 13-3 (two games in one program; `tools/pair-check.sh`) and 13-4 (TCP and `trs_server`) and 13-5 (first playable: join by the menu, Host & Play; `tools/join-check.sh`) and 13-6 (the rest of the client: teams, PvP, names, pings, server list, map per server) and 13-7 (the server program: config file, console, bans, worlds; `tools/server-check.sh`) and 13-8 (traffic measured with 4 to 64 players, the line squeezed; `game_pair_check traffic`) and 13-9 (the gate: the nine differences fixed, long sessions equal; plan 76 "13-9 status") are done; what is left of step 13 is that the user plays; step 12 (threads) is built and checked: `plans/77-step-12-threads.md`, 12-0 to 12d, the user still plays it; **a beta as an AppImage is built (`plans/78-beta-appimage.md`, `tools/build-appimage.sh`)**; the clean-up of old Rust code is done (plan 75, "Clean-up status"; many files of `terraria_rs` named below no longer exist); then, each on the user's go: 14 (about 12,000 to 17,000 lines by hand, estimated 2026-12-25), visual parity**; step 11 is split below: step 11 is done, 11-0 and 11a to 11f (plan 73); order decided by the user 2026-12-23: all Rust porting first, threads later = 15, 13, 15b, 12, 14. Step 15 (world generation) is CLOSED (plan 74, 15-0 to 15-9): the C# server and the native client make new worlds with the native generator, equal to vanilla. Open after it: nothing (both gaps of "15-9 status" are closed: world saving, and character creation in 15b-3). Next in the order: 13 (netcode), waits for the user's go. Client check: `tools/new-world-check.sh`; server check: `tools/worldgen-host-check.sh`. Gate: `tools/worldgen-check.sh`; all seeds: `tools/worldgen-seeds.sh`; reference worlds in `~/.cache/trs-worldgen` (7 GB, can be made again)**
(below, "What the 10b gate must cover"; plan 72 "10b-12c, 10b-13, 10b-5 and the drop table status"). Stop after it and report.

**2026-12-26, on the user's request:** the scene behind the main menu is drawn (sky, sun, moon, clouds, hills), and sunrise/sunset colours in worlds too: end of `plans/78-beta-appimage.md`. The AppImage is rebuilt with it. The same day: the beta for Windows, `tools/build-windows.sh`, `plans/79-windows-build.md` (tested with Proton, not on a real Windows).

**Step 14, the mod loader (2026-12-27): built and checked, waits for the user to play it.** `plans/82-step-14-mod-loader.md` (a result for each sub-step; it corrects `PLATFORM_ARCHITECTURE.md` §10), `docs/MODS.md` (how to write a mod), examples `rust/mods/{sample,frost,hearth}`. Mods lie in `Saves/Mods` and run only in games from the title's *Mods* menu (Single Player, Multiplayer, Manage Mods, Mod Settings), which has its own characters and worlds in `Saves/Modded`. Hooks come from translator rules (`tools/worldgen-translate/ModSource.cs`, `ModHooks.cs`; after a change `run-state.sh`); the game's side is `trs_game/src/mods/`, the window's `trs_client/src/{mod_items,mod_show}.rs`. Tools: `tools/new-mod.sh`, `build-mod.sh`, `check-mods.sh`, `mods-join-check.sh`. Things of mods without their mod wait in `FILE.mods` beside the save. **Link numbers** approved for all of step 14: down 0x9A, 0x9B, 0x9C, client actions 11 and 12, net module 15; next free: down 0x9D, up 0x94, client action 13, command kind 31. 14h (players without the server's mods) is optional, only when asked. Next after the user has played it: what they find.

**Mods of tModLoader (2026-12-28):** Mods, Manage Mods, "Translate tModLoader Mods" lists the `.tmod` files of this computer and runs the mod translator (`mod-translator/`, its README) on the marked ones, beside the game (`trs_client/src/menu_client/mods.rs`; finder and runner: crate `trs_tmods`). `terraria-rs --translate` shows the launcher's own page for the same (`trs_setup/src/translate.rs`; without a player: `TRS_TRANSLATE_SHOTS=folder TRS_TRANSLATE_PICK=name,name`). `TRS_LAUNCHER` tells the client the folder the player keeps the game in. Since the same day it also takes mods made of code only (Vein Miner and the like): keys, settings, `GlobalTile/Item/NPC/Projectile`, `ModSystem`, commands, packets, lists and lambdas; what is still missing stands in its README. The game got for it: `tile_NAME_struck`, `tile_NAME_near`, `item_NAME_tick`, `player_start`, `player_enter`, and `Item`/`Tile` in the mod API. The settings of mods (same day, asked by the user): numbers have a bar and can be typed, a setting can be a list of tiles, items, NPCs, projectiles or buffs (`of = "tiles"`; edited on a page of its own, `set_list`/`change_list` in the API; the translator makes them of `List<TileDefinition>` and its like), the keys also stand in vanilla's Controls page (a section for each mod, with its name), and Mod Settings opens from the settings window of a world; what is saved counts from the next tick (`mods/settings.rs`: `SAVED`), in a game with others the server's for shared ones. Check: `tools/capture/mods-settings.script`.

**Calamity (2026-12-28, asked by the user):** a mistake in a mod's function leaves out only that function, no longer the whole mod; many more hooks and values for mods (`docs/MODS.md`); the translator takes most of Calamity over (`mod-translator/README.md` says what is missing), in about four minutes; the Translate page shows how far it is with the bar of the world creation (`Page::progress` in `trs_ui/src/cards.rs`, `part` in `trs_tmods/src/job.rs`). Waits for the user to play it.

**Three reports (2026-12-29):** the wheel in Controls and the settings lists; the page with a bar while a world with mods opens (`Shown::Loading` in `menu_client/mods.rs`, read by a thread of its own in `main.rs`); layers of the interface that a mod draws itself (`draw_sprite`, `text_size`, `VIEW_*` in `docs/MODS.md`; the translator's `src/Drawn.cs`), so Calamity's difficulty selector is there in the inventory. Not there: the choice is not sent to other players, several other windows of Calamity (its `report.md`, "layers"). Waits for the user to play it.

**What the translator leaves out (2026-12-29, asked by the user):** six stages, `plans/84-translator-gaps.md`; how each one goes is written there (build a part, tiny mod, compare; then all of Calamity once, fix, one last test). **Stage 1 is built and checked and waits for the user to play it:** biomes that code decides, mounts, prefixes, townspeople, shops, buttons in talks (`mods/{biomes,gear,npcs}.rs`, `tests/mods_land.rs`; translator `src/Land.cs`). **Stages 2 to 6 are built and checked too** (2026-12-29, in one go with one full check of Calamity at the end): what changes blows, vanilla's bosses, world making, weapons and changed vanilla things, pictures (`mods/{blows,uses}.rs`, `tests/mods_full.rs`; what is still left out stands in the plan). They wait for the user to play them. Installed mods must be translated again (`made` 7); a mod's biomes and buildings are only in worlds made after that.

**Visual parity (2026-12-26): planned on the user's request, before step 14:** `plans/80-visual-parity.md`, V-1 to V-11, all built the same day and waiting for the user to play them (items, falls, moving tiles, layers, Moon Lord, Wall of Flesh, event skies, last projectiles, rings and shields; plants and hanging tiles that move, pylons, relics, dials, colours of the sight potions; things on furniture, kites and leashed critters, waves, player details, dyes, what buffs show, particles, rulers, wire menu, Journey page, sun flare, screen shake, townspeople's weapons). Shift, Ctrl and Alt clicks on slots and the Journey grid of unlimited items followed the same day (plan 81). With V-4 a fault in play was fixed: biomes, campfires, banners and candles around the player were only noticed after a teleport (plan 80, Status). Both packages in `dist/` were rebuilt on 2026-12-26 with all of them. After the user's first test on another computer the port's folder lies beside the program (chosen at the first start), and the menu's music, its pointer and full screen are fixed (plan 78, end); both packages have that too. The user's list of title-menu faults is fixed the same day, and the scenes of the credits play (end of plan 80). After the user's next test: the naming page, the characters in the menu, the world's music and all sound effects (new kind 0x99; end of plan 80).

**Menus, settings, scrolls and the map (2026-12-26, asked by the user): done, waits for the user to play it:** `plans/81-menus-and-controls.md` (what was wrong, what is left). Link numbers: client actions sub-kinds 6 = settings, 7 = a sign's text or a chest's name (in parts), 8 = close a sign, 9 = builder icon, 10 = info icon (next free 11); command kind 30 = clicks with keys held and the Journey grid; next free command kind 31, up 0x94, down after 0x99.

**World saving (2026-12-24): done.** The native client saves the world, the character and the map on Save & Exit, on exit and by the autosave (plan 74, "World saving status"). Next in order: **step 15b, no C# left (plan 75, sub-steps 15b-0 to 15b-12, planned 2026-12-24)**, then 13, 12, 14. **15b-0 is done** (state in `trs_game`, empty host, checks: plan 75 "15b-0 status"); **15b-1 is done** (wiring and logic sensors translated and equal to vanilla, `tools/game-calls.sh`: plan 75 "15b-1 status"). **15b-2a is done** (`Game::start()` equals vanilla's start state: `tools/start-state.sh`, `game_start_check`, plan 75 "15b-2a status"). **15b-2b is done** (`Game::initialize` runs vanilla's `Main.Initialize`; 89 of 2,991 fields wait for 2c, 2d and 15b-7: `game_start_check --initialize`, plan 75 "15b-2b status"). **15b-2c is done** (items, recipes, mounts, armour sets; 14 fields left: plan 75 "15b-2c status"). **15b-2d is done** (tables behind interfaces; only the 2 fields of 15b-7 left, `game_start_check --initialize` exits 0: plan 75 "15b-2d status"). **15b-2e is done, 15b-2 is closed** (every left-out field has a step, `left_out_steps.txt`; tables that exist twice are held equal by `trs_game/tests/one_table.rs`: plan 75 "15b-2e status"). **15b-3 is done** (native load and save of worlds and characters with vanilla's bytes, `trs_game/src/files.rs`; creating a character writes its file: `tools/file-state.sh`, `game_file_check`, plan 75 "15b-3 status"). **15b-4 is done** (the living world, equal to vanilla in every call on nine worlds: `tools/life-calls.sh`, plan 75 "15b-4 status"). The user said on 2026-12-24 to run 15b-4 to 15b-11 without a stop between steps. Next: 15b-5 players and items, the rest. The 10b gate has to run before 15b-12. **15b-1 to 15b-8 are done** (plan 75, "15b-5 to 15b-8 status": vanilla's whole tick runs natively and equals vanilla). **15b-9 and 15b-10 are done**: the native client plays with the Rust host `trs_host` by default, no C# runs (plan 75, "15b-9 status" and "15b-10 status"); `NATIVE_HOST=0` in `tools/run-native-preview.sh`, `tools/capture-port.sh` and `tools/new-world-check.sh` takes the C# host. **15b-11 is done** (smoke tests and repairs, "15b-11 status"). **Stopped here: next is the 10b gate (quiet machine), then 15b-12 (removing the C#); both need the user's go.**


## Next actions (approved by the user 2026-12-21; start only when the user says so)

1. DONE (commit 47244679): the GrabItems failure path. A failing or declining native entry 979 now falls back to `GrabItemsCSharp` once; the cause of the "nothing picked up" smoke result is NOT explained by reading the code; the next smoke run must check it (plan 72 "10b-8 GrabItems fixes status").
2. DONE (commits 37c13c3f part A, cfc68cff part B): the world-item pump's player-inventory view, `ItemSpace`/`CanPullItem` and `PickupItem` native (through the ported `GetItem`, effects queued in vanilla's order, services 10-14). Plan 72 "10b-8 GrabItems fix 2 status". Smoke check: the script and what to compare are there; the known duplicate-on-failure risk is noted there too.
3. 10b-8 part 5 (a) stop 1 DONE (plan 72 "10b-8 part 5 (a) stop 1 status", commit 2fa5bdb0): `UpdateBootVisualEffects` native (entry 982); 3 of 26 small calls done (with 73987c3e and 34d291dc in part 5). NEXT (waiting for the user): question 4 in plan 72 (hideMisc, portable stool and isLockedToATile are not in the record or facts); then the rest of the (a) stops (about 6 each: `UpdateMinionTarget` needs NPC facts, `UpdateDyes` is about 250 C# lines); then (c) group by group (the nested sub-entry driver, approved), then (b) SelectedItemState (approved with four client-kept fields). Smoke test after each stop (scripts in `scratch-repro/visual/n10b8-*.script`), then ask.
4. 10b-8 part 5 (a) stop 2 DONE (plan 72 "10b-8 part 5 (a) stop 2 status"): the approved state (record fields for the stool and `isLockedToATile`, facts bit for `hideMisc[1]`) and `UpdatePortableStoolUsage` 983, `TryPortalJumping` 984, `UpdatePetLight` 985, `UpdateMinionTarget` 986 native (7 of 26 small calls). NEXT (waiting for the user): `UpdateDyes` as its own stop (about 250 C#), or the nested sub-entry driver groups, then (b) `SelectedItemState`.
5. DONE (plan 72 "10b-8 fixes before the next stop"): entry 983's failure was a missing `ItemEntryMethods` row for entry 200 (`ResizeHitbox`; not a nested-entry limit), added; the other new entries checked, no further gap; a GrabItems failure after a pickup service now keeps the rows done and finishes instead of re-running the managed loop. NEXT (waiting for the user): `UpdateDyes` as its own stop, or the nested sub-entry driver groups, then (b) `SelectedItemState`.
6. 10b-8 part 6 DONE (plan 72 "10b-8 part 6 status"): the sitting, sleeping, shimmer-unstuck and intention-guesser updates run natively inline in the body (CALLs 171, 172, 175, 176 removed; record fields for their state; services 262000-262004). NOT ported: the eye helper and the tag effect stack (CALLs 173, 174 stay; reasons in the plan). Part 5 (the rest of (a), (c), (b)) still waits.
7. 10b-8 nested driver, group 1 DONE (plan 72 "10b-8 nested driver, group 1 status"): `player/nested.rs` runs a hooked entry inside the Update pump; CALLs 89 (`PlayerFrame`, two sites) and 108 (`WingFrame`) removed. NEXT groups (each waits for the user): movement (CALLs 1, 6, 10, 17, 18), buffs/equips/regen (67, 68, 70), dead/ghost (86, 87); then the rest of (a), then (b) `SelectedItemState`.
8. 10b-8 nested driver groups 2-4 DONE (plan 72 "10b-8 nested driver, groups 2-4 status", commits 16bd96dd, fab06b0b and the group 4 commit): CALLs 1, 6, 10, 17, 18 (movement), 70 (regen), 86, 87 (dead, ghost) run inside the Update pump; CALL 104 inside dead/ghost and CALL 538 are inline. STILL CALLs: 67 `UpdateBuffs`, 68 `UpdateEquips` (they read the 101-row item table; the Update entry has none), 108-style entries are done. NEXT (waits for the user): the rest of part 5 (a) (`UpdateDyes`, ...), then (b) `SelectedItemState`; the question on item rows for 67/68.
9. DONE (plan 72 "10b-8 counter hook and UpdateDyes status", commits d0b77f2e and the UpdateDyes commit): the nested driver's per-entry runs and failures reach the host's counters and its once-per-entry log, and the host's route/PLAYER_LIVE/global switch is honoured (a disabled entry takes the old CALL); `UpdateDyes` native as entry 987 (101 item rows, still reached through its CALL 66). UpdateBuffs and UpdateEquips stay CALLs for good (user). NEXT (waits for the user): the other small calls of part 5 (a), then (b) `SelectedItemState`.
10. DONE (plan 72 "10b-8 part 5 (a) last stop status"): 20 of the 26 small calls native (inline, fast path, entries 988/989, presentation 263500, services unit 63); 6 stay CALLs with reasons (PlayInstruments, SpawnMinionOnCursor, GetHurtTile, UpdatePettingAnimal, UpdateNearbyInteractableProjectilesList, StopVanityActions). NEXT (waits for the user): (b) `SelectedItemState`.
11. DONE (plan 72 "10b-8 SelectedItemState status" and "10b-8 close-out"): `SelectedItemState.Update()` / `Select(int)` native as entries 990 / 991 through a struct-level hook (four approved record fields); 10b-8 is complete. 
12. DONE (plan 72 "10b-9a status", commits 6d01dd94, 2ebbb470, 85b8ac2a and the docs commit): `WorldGen.KillTile_MakeTileDust` (2,601 C#) native: `rust/crates/terraria_rs/src/tile_dust/` (parts 1-3, `ffi.rs`), `TileDustBridge.cs` / `TileDustSpawn.cs`, rewriter mode `tile-dust-native` applied to both trees (hook ON under RUST_LIVE; log line `[TILE-DUST] KillTile_MakeTileDust picks its dust natively`); `tools/tile-dust-diff.sh` runs the pristine method against the native path on 35M cases, 0 mismatches. NEXT (waits for the user): the coordinator's smoke test of 10b-9a, then 10b-9b1 (`KillTile_GetItemDrops`).
13. DONE (plan 72 "10b-9b status", commits 9598cbfd, 8a81a1b7, 1d717063 and the docs commit): `WorldGen.KillTile_GetItemDrops` native: `rust/crates/terraria_rs/src/tile_drops/`, `TileDropsBridge.cs`, rewriter mode `tile-drops-native` applied to both trees (hook ON under RUST_LIVE; log line `[TILE-DROPS] KillTile_GetItemDrops runs natively`); `tools/tile-drops-diff.sh`: 32M cases, 0 mismatches. NEXT (waits for the user): the coordinator's smoke test of 10b-9b, then 10b-9c (`PlaceTile`, `KillTile_PlaySounds`).
14. DONE (plan 72 "10b-9c status", commits 18c75959, 4f868411 and the docs commit): `WorldGen.PlaceTile` and `KillTile_PlaySounds` native: `rust/crates/terraria_rs/src/tile_place/`, `TilePlaceBridge.cs`, generated `TilePlaceHelpers.cs` (`tools/gen-tile-place.py [--check]`), rewriter mode `tile-place-native` applied to both trees (hook ON under RUST_LIVE; log line `[TILE-PLACE] PlaceTile and KillTile_PlaySounds run natively`); `tools/tile-place-diff.sh`: 328,000 cases, 0 mismatches. NEXT (waits for the user): the coordinator's smoke test of 10b-9c, then 10b-9d (`TileObject.CanPlace`/`Place`/`GetTileData`/`IsTileReplaceable`).
15. DONE (plan 72 "10b-9d status", commits for part 1, part 2 and the docs): `TileObject.CanPlace`, `TileObject.Place` and `WorldGen.IsTileReplaceable` native: `rust/crates/terraria_rs/src/tile_object/`, `TileObjectBridge.cs`, rewriter mode `tile-object-native` applied to both trees (hook ON under RUST_LIVE; log line `[TILE-OBJECT] TileObject.CanPlace, TileObject.Place and IsTileReplaceable run natively`); `tools/tile-object-diff.sh`: 255,699 cases, 0 mismatches. NEXT (waits for the user): the coordinator's smoke test of 10b-9d, then 10b-9e (hits on players).
16. DONE (plan 72 "10b-9e status", main session 2026-12-22): `Projectile.StatusPlayer`, `StatusPvP` (with `ApplyBuffTo`) and `SelfHurtPlayers` (with `Main.DamageVar`, `IsDamageDodgeable`) native: `rust/crates/terraria_rs/src/proj_status/`, `ProjStatusBridge.cs`, rewriter mode `proj-status-native` applied to both trees; `tools/proj-status-diff.sh`: 432,000 cases, 0 mismatches; smoke clean (bomb self-hit native). Found on the way, pre-existing (not 9e): after a bomb blast the native run picks up 1 of 6 wood-wall drops (managed 6); goes to the gate list. NEXT (waits for the user): 10b-9f (explosions and tile hits).
17. 10b-9f part 1 DONE (plan 72 "10b-9f part 1 status", bc7dd52f): the blast on tiles and walls native; harness `tools/proj-explode-diff.sh` 320,000 cases equal; smoke: the native blast equals the managed blast in place. Pre-existing differences against `NATIVE_SIM=0` found (tile frames after a blast, world-item stacking): gate list. 
18. 10b-9f part 2 DONE (plan 72 "10b-9f part 2 status"): `AI_147_Explosion`, `CreateGroundExplosion`, `DoRainbowCrystalStaffExplosion` native; `tools/proj-burst-diff.sh` runs on the game's own Mono with the real FNA.dll, 60,000 cases equal; smoke clean (Celebration Mk2, 60 native bursts). 10b-9f CLOSED. 
19. 10b-9g1 DONE (plan 72 "10b-9g1 status"): NewNPC, ReleaseNPC, PlaceLiquid, AddWater native; `tools/spawn-liquid-diff.sh` 100,000 cases equal; smoke clean. 
20. 10b-9g2 DONE (plan 72 "10b-9g2 status"): tee placement, club check, hole-in-cup effects native; `tools/golf-diff.sh` 32,000 cases equal; smoke clean. 10b-9g CLOSED. 
21. 10b-9h1 DONE (plan 72 "10b-9h1 status"): `WorldGen.KillTile` native; `tools/tile-kill-diff.sh` 20,088 cases equal; smoke clean. Census rerun (plan 72 "10b-9h census"). 
22. 10b-9h2a DONE (plan 72 "10b-9h2a status"): wall dust and sound native; `tools/wall-kill-diff.sh` 33,600 cases equal; smoke clean. 
23. 10b-9h2b DONE (plan 72 "10b-9h2b status"): wall drops and `KillWall` native; harness 43,200 cases equal; smoke clean. 
24. 10b-9h2c DONE (plan 72 "10b-9h2c status"): HitTile, CanKillTile, wire tools, Actuate native; harnesses `tools/hit-tile-diff.sh` (Mono) and `tools/tile-kill-diff.sh` equal; smoke clean (mining and wiring).
25. 10b-9h2d DONE (plan 72 "10b-9h2d status"): armour and accessory visuals native (`player_visuals/`, generated field table `tools/gen-player-visuals.py [--check]`, `PlayerVisualsBridge.cs`, mode `player-visuals-native`, unit 58 glue 258103-258105); harness `tools/player-visuals-diff.sh` (Mono) 48k equal; smoke clean.
26. 10b-9h2e DONE (plan 72 "10b-9h2e status"): ChangeDir, RemoveAllGrapplingHooks, PlayerNoSpaceTeleport, QuickMinecart(Snap), IsRope, CanMount, TryDismountWithResult, BigMimicSummonCheck, GasTrapCheck native (`player_misc/`, `PlayerMiscBridge.cs`, mode `player-misc-native`); the gem scan, `movementAbilitiesCache` and `doorHelper` glue stay managed services (decided there); harness `tools/player-misc-diff.sh` (Mono) 25k equal; smoke clean. 10b-9 CLOSED.
27. 10b-10a1 DONE (plan 72 "10b-10a1 status"): part a1 of `NPC.HitEffect` native with the frame for a2-a8 (`npc_hit/`, coverage table `tools/gen-npc-hit.py [--check]`, `NpcHitBridge.cs`, mode `npc-hit-native`, `[NPC-HIT]`, capture event `npchit`); harness `tools/npc-hit-diff.sh` (Mono) 60k equal, 22 breaks caught; smoke clean.
28. 10b-10a2 DONE (plan 72 "10b-10a2 status"): part a2 native (`npc_hit/a2.rs`, 120 types); frame fix (op values in `args[14]`: `-0f` read as a throw before); harness 40k equal, 24 breaks caught; smoke clean.
29. 10b-10a3 to a8 DONE (plan 72 "10b-10a3 to a8 status"): `NPC.HitEffect` native for all 697 types; a3-a8 generated by `tools/gen-npc-hit-parts.py [--check]`; the harness runs the whole method (80k equal) and has a mutation mode (`NPC_HIT_MUTATE=1`); smoke over 575 types equal. 10b-10a CLOSED. 
30. 10b-10b DONE (plan 72 "10b-10b status"): the spawn code was native since ABI 31; now compared live with vanilla (`tools/spawn-diff.sh`, 224k cases, 0 differences; `SPAWN_DIFF_MUTATE=1`); `SpawnBoss` with target 255 fixed. c1 and c2 shrank to `BuffApplyVFX` (the rest is native since ABI 30). Look for the `PortDiag` hook in `server/` before starting any row.
31. 10b-10c and 10b-10d DONE (plan 72 "10b-10c and 10b-10d status", commit 189ef6fb): the NPC buff effects, lights, teleport effects, idle and critter sounds, alt texture and the `NPCLoot` wrapper native: `terraria_rs/src/npc_vfx/`, `NpcVfxBridge.cs`, mode `npc-vfx-native`, harness `tools/npc-vfx-diff.sh` 160k equal (`NPC_VFX_MUTATE=1`). 10b-10 CLOSED.
32. 10b-11 DONE (plan 72 "10b-11 status"): item visuals, monster pick-ups, shimmering, `ItemSpace`, `Item.Prefix`, crafting and the reforge native: `terraria_rs/src/item_fx/`, `ItemFxBridge.cs`, mode `item-fx-native`, harness `tools/item-fx-diff.sh` 149k equal, smoke `tools/capture/items.script`. It also fixed crafting, reforging, hair changes and every UI click in the native client (four causes, listed there).
33. 10b-12a1 DONE (plan 72 "10b-12a1 status"): `Player.TileInteractionsUse` native up to the beds: `terraria_rs/src/tile_use/`, `TileUseBridge.cs`, mode `tile-use-native`, harness `tools/tile-use-diff.sh` 320k equal, smoke `tools/capture/tileuse.script`. Open: a pylon click does not open the client's map; pylon teleport and clothes window commands decline on the linked host. NEXT (waits for the user): 10b-12a2.
34. 10b-12a2 DONE (plan 72 "10b-12a2 status"): the rest of `Player.TileInteractionsUse` native (`tile_use/more.rs`), harness 380k equal, smoke `tools/capture/tileuse2.script`. Signs, the clothes and hair windows, and command kinds 18 and 19 now work on the linked host. Open: the clothes window's colours do not reach the host, and a pylon click does not open the client's map (both need a link addition: ask the user).
35. 10b-12b DONE (plan 72 "10b-12b status"): the world's chest writers, the hopper and chest-fed extractinator, the Travelling Merchant's arrival and the track switches native (`terraria_rs/src/chest_use/`, `ChestUseBridge.cs`, mode `chest-use-native`), harness `tools/chest-use-diff.sh`, smoke `tools/capture/chests.script`. Hoppers now work on the linked host. The extractinator drop table is still managed and has no plan row.
36. 10b-12c, 10b-13, 10b-5 and the extractinator drop table DONE (plan 72 "10b-12c, 10b-13, 10b-5 and the drop table status"): `town_rooms.rs`, `smart_interact.rs`, `chest_use/extract.rs`, mode `town-smart-native`, harness `tools/town-smart-diff.sh`, scenes `tools/capture/town.script`, `clothes.script`. Link frames down 0x95 and up 0x93, command kinds 28 and 29. The client has the housing page, banners, chat typing, clothes colours and the full map. NEXT (waits for the user): the 10b gate.
Details: plan 72 "User answers (2026-12-21)". Architecture decision 7 (heavy-mod performance) is in `PLATFORM_ARCHITECTURE.md` §13.

## Where the project stands

- **Goal:** Terraria ported to native Rust/Vulkan, the same input giving the same gameplay and look as vanilla
  (`VALIDATION_RULES.md`). 1.0 needs every step through 15b ("No C# left"). Order of work: `PLATFORM_ARCHITECTURE.md` §11.
- **Done:** steps 0b, 1-9, 10a (the native Rust client plays against the headless C# host over loopback; FNA and the C#
  client are gone), the 10a visual rounds 1-10, and 10b-0, 3, 4, 6, 7, 8, 9 and 10a (below).
- **Snapshot** v60, **command kinds** up to 29, **typed link frames** down 0x81-0x95 and up 0x90-0x93 (next free: down 0x96, up 0x94).
- **Head:** `master`, local only. **Not pushed**: origin is at `759a006`, about 1,640 commits behind. Push only when the user
  asks.

## Step 10b so far (plan 72 has every detail and commit)

| Sub-step | State | What it did |
|---|---|---|
| 10b-0a/0b/0c | DONE | The native sim modules (player, NPC, projectile, items, loot, drops, shops, native tile grid) run in the linked host **by default** (`tools/capture-port.sh` and `tools/run-native-preview.sh`; `NATIVE_SIM=0` gives vanilla's managed code). With them on, the player moves exactly as in vanilla on every tick of the 45 arena phases. Fixed on the way: script events one tick late (wings, mounts, falls), the respawn camera call on the headless host, the item reservation, hotbar hover, raw tooltip keys, net-id NPC textures. |
| 10b-1 | DONE earlier | The census of what still reaches C#. |
| 10b-3a | DONE | Rewriter mode `tile-grid-native-write`: while the grid is live (`RUST_LIVE`), a bound `Tile` setter writes only its own field into the native record. The native grid is the only tile store. |
| 10b-3b | FOLDED into 10b-9 (user) | Chest contents were already native, the live liquid pass already runs on the native grid; the liquid lists, `AddWater`/`DelWater` and the merge checks move with their callers in 10b-9. |
| 10b-4a | DONE | `Main.UpdateTime`, `UpdateTime_StartDay`, `UpdateTime_StartNight` run in Rust (`rust/crates/terraria_rs/src/sim/world_time.rs`): the first native tick phase. C# side `csharp/common/PortDiag/WorldTimeBridge.cs`, rewriter mode `world-time-native`. The questions about players and NPCs stay calls into C# until 10b-8/10b-10 (part 3 folded). |
| 10b-4b | DONE | `UpdateTime_SpawnTownNPCs` in Rust (same module). |
| 10b-7 | DONE (user: port it now) | The coin-loss revenge system (`sim/revenge.rs`, `RevengeBridge.cs`, mode `revenge-native`) and the weighted pressure plates (`sim/plates.rs`, `PlateBridge.cs`, mode `plates-native`, with .NET `Dictionary` slot order) run natively. The one-line phase statements stay host statements until 15b. |
| 10b-6 | DONE | Dust, gore, floating text needed nothing (server no-ops). The leashed entities (kites, critters) run natively on the dedicated host: `sim/leashed.rs` (store, sections, update loop, anchor, net payloads), `leashed_critter.rs` (base, Walker, Flyer, Jumper, 18 small classes), `leashed_kite.rs`; `LeashedBridge.cs` (+`LeashedBridgeKite.cs`), rewriter mode `leashed-native`; log line `[LEASHED] the leashed entities (kites, critters) run natively`. Only netMode 2 goes native. Plan 72 "10b-6 status". |
| 10b-8 | DONE (plan 72 "10b-8 close-out"; smoke checks collected there for the 10b gate) | (history of the parts follows) Parts 1-4 as before (WingFrame 928, PlayerFrame 929, visuals 944-953, QuickBuff 960, QuickMount 961, unit 61: 976-979; GrabItems and its fixes, plan 72 "10b-8 GrabItems fix 2 status"). Part 5 (2026-12-21, Haiku agent): (c) the visual CALLs run inline in the Update bodies (`u59_visuals::inline_presentation`, commit 34d291dc; CALLs 98-100, 102-104 (unit 2), 103, 106, 107, 109, 111 gone); (a) `UpdateMiscCounter` (980, inline too) and `CanConsumeConsumableItem` (981) native (73987c3e). Open: the other 24 small calls (each needs an entry, rewriter row and often a service), `SelectedItemState` (not built: four client-kept fields), and the round trips that need a nested sub-entry driver in the pump (CALLs 89 `PlayerFrame`, 108 `WingFrame`, 1, 6, 10, 17, 18, 67, 68, 70, 86, 87). |
| 10b-9a | DONE (smoke clean) | `WorldGen.KillTile_MakeTileDust` native (`tile_dust/`, mode `tile-dust-native`, `[TILE-DUST]`); plan 72 "10b-9a status". |
| 10b-9b | DONE (smoke clean) | `WorldGen.KillTile_GetItemDrops` native (`tile_drops/`, mode `tile-drops-native`, `[TILE-DROPS]`); plan 72 "10b-9b status". |
| 10b-9c | DONE (smoke clean) | `WorldGen.PlaceTile` and `KillTile_PlaySounds` native (`tile_place/`, mode `tile-place-native`, `[TILE-PLACE]`); plan 72 "10b-9c status". |
| 10b-9d | DONE (smoke clean, 016e5f9c) | `TileObject.CanPlace`/`Place` and `IsTileReplaceable` native (`tile_object/`, mode `tile-object-native`, `[TILE-OBJECT]`); plan 72 "10b-9d status". |
| 10b-9e | DONE (smoke clean) | `Projectile.StatusPlayer`/`StatusPvP`/`SelfHurtPlayers` native (`proj_status/`, `ProjStatusBridge.cs`, mode `proj-status-native`, `[PROJ-STATUS]`); `Player.Hurt` and `GetMeleeCollisionData` were already native; plan 72 "10b-9e status". |
| 10b-9f | DONE (smoke clean) | blast on tiles and walls native: `Kill_ExplodeTiles`, `ExplodeTiles`, `ShouldWallExplode`, `CanExplodeTile`, `ExplodeCrackedTiles` (`proj_explode/`, `ProjExplodeBridge.cs`, mode `proj-explode-native`, `[PROJ-EXPLODE]`); part 2: the visual bursts native (`proj_burst/`, `ProjBurstBridge.cs`, mode `proj-burst-native`, `[PROJ-BURST]`; harness on the game's Mono with the real FNA.dll); plan 72 "10b-9f part 1 status" and "part 2 status". |
| 10b-9g1 | DONE (smoke clean) | `NPC.NewNPC`, `ReleaseNPC`, `WorldGen.PlaceLiquid`, the `Liquid.AddWater` body native (`npc_new/`, `liquid_place/`, `NpcNewBridge.cs`, `LiquidPlaceBridge.cs`, modes `npc-new-native`, `liquid-place-native`); 9g2 (golf, ~700) waits; plan 72 "10b-9g1 status". |
| 10b-9g2 | DONE (smoke clean) | golf leftovers native (`golf_tee/`, `GolfTeeBridge.cs`, `proj_burst` golf burst, mode `golf-native`, `[GOLF]`); the ball physics was already native (ABI 27); plan 72 "10b-9g2 status". 10b-9g CLOSED. |
| 10b-9h1 | DONE (smoke clean) | `WorldGen.KillTile` native (`tile_kill/`, `TileKillBridge.cs`, mode `tile-kill-native`, `[TILE-KILL]`); census rerun gives the 9h2 list; plan 72 "10b-9h1 status" and "10b-9h census". |
| 10b-9h2a | DONE (smoke clean) | wall dust and sound native (`wall_kill/`, generated `gen.rs` by `tools/gen-wall-kill.py`, `WallKillBridge.cs`, mode `wall-kill-native`, `[WALL-KILL]`); 9h2b-e wait; plan 72 "10b-9h2 measure and split" and "10b-9h2a status". |
| 10b-9h2b | DONE (smoke clean) | wall drops and `KillWall` native (generated drop table, `KillWall`/`CheckFailure`/`DropItems`, same mode and bridge); plan 72 "10b-9h2b status". |
| 10b-9h2c | DONE (smoke clean) | `HitTile` native on the pinned managed buffer (`hit_tile/`, `HitTileBridge.cs`, mode `hit-tile-native`), `CanKillTile`, the wire tools and `Wiring.Actuate` native (`tile_kill`, mode `tile-kill-native`); plan 72 "10b-9h2c status". |
| 10b-9h2d | DONE (smoke clean) | armour and accessory visuals native (`player_visuals/`, generated `fields.rs` and `PlayerVisualFields.g.cs` by `tools/gen-player-visuals.py`, `PlayerVisualsBridge.cs`, mode `player-visuals-native`, `[PLAYER-VISUALS]`); plan 72 "10b-9h2d status". |
| 10b-9h2e | DONE (smoke clean) | the small player, mount and chest methods native (`player_misc/`, `PlayerMiscBridge.cs`, mode `player-misc-native`, `[PLAYER-MISC]`); three glue services stay managed; 10b-9 CLOSED; plan 72 "10b-9h2e status". |
| 10b-10a1 | DONE (smoke clean) | `NPC.HitEffect` part a1 native (`npc_hit/`, generated coverage table, `NpcHitBridge.cs`, mode `npc-hit-native`, `[NPC-HIT]`); 77 NPC types native; plan 72 "10b-10a1 status". |
| 10b-10a2 | DONE (smoke clean) | `NPC.HitEffect` part a2 native (`npc_hit/a2.rs`); 120 NPC types native; frame fix for `-0f` op values; plan 72 "10b-10a2 status". |
| 10b-10a3 to a8 | DONE (smoke clean) | `NPC.HitEffect` native for all 697 types (`npc_hit/a3.rs`-`a8.rs`, generated by `tools/gen-npc-hit-parts.py`); 10b-10a CLOSED; plan 72 "10b-10a3 to a8 status". |
| 10b-10b | DONE (smoke clean) | Spawning: native since ABI 31, live comparison `tools/spawn-diff.sh` 224k equal, `SpawnBoss` target 255 fixed. |
| 10b-10c, d | DONE | plan 72 "10b-10c and 10b-10d status". |
| 10b-11 | DONE | Item services, crafting, prefix rolls, reforge (plan 72 "10b-11 status"). |
| 10b-12a1 | DONE | Tile clicks native up to the beds (plan 72 "10b-12a1 status"). |
| 10b-12a2 | DONE | Tile clicks fully native: signs to the minecart track (plan 72 "10b-12a2 status"). |
| 10b-12b | DONE | Chest writers, merchant arrival, track switches native (plan 72 "10b-12b status"). |
| 10b-12c, 13, 5, drop table | DONE | Town rooms and banners, chat, smart cursor and interact, extractinator drops (plan 72 "10b-12c, 10b-13, 10b-5 and the drop table status"). |
| 10b gate | DONE 2026-12-25, on the Rust host: plan 75 "10b gate result" (results, two repairs, one visual gap, what is not covered). |

### Step 11, proposed split (2026-12-23; all done)

The sim runs outside the client (the C# host process), and since 11a the link has its own thread. Since 11c `SimLink::tick_with`
(`trs_client/src/frame.rs`) waits about 6 ms for the first late tick, not at all while ticks are slow, then the frame draws the newest state again. Estimates, hand-written lines:

| Part | What | Lines |
|---|---|---|
| 11-0 | **DONE 2026-12-23** (plan 73): the slow native tick, 34 ms to 13-15 ms in the same scenes (town alone 10.7 ms; `NATIVE_SIM=0` about 3 ms). The cost was record copying in the C# bridges | done |
| 11a | **DONE 2026-12-23** (plan 73): the link on a sim thread; `TripleBuffer` (`sim/snapshot.rs`) atomic; one-time data in an ordered queue (`sim_events.rs`). Still one tick per frame, no speed gain yet | done |
| 11b | **DONE 2026-12-23** (plan 73): the 60 Hz tick clock on that thread (`sim_clock.rs`), at most 8 catch-up ticks, dropped ticks counted; clicks kept until a tick takes them. Captures stay in lock-step (`TRS_TICK_CLOCK=1` puts one on the clock) | done |
| 11c | **DONE 2026-12-23** (plan 73): frames go on without a late tick; each tick's events and animation steps run once. `TRS_SLOW_TICK_MS=N` slows the ticks for tests. Also fixed: the NPC and sign dialog never drew | done |
| 11d | **DONE 2026-12-23** (plan 73): 95 ms longer frames keep 59.8 ticks/s, 41 ms longer ticks keep 60 FPS. A loaded world (two bosses, 70 NPCs) went from about 50 to 20-28 ms a tick: still over 16.7 ms: 11f fixed it | done |
| 11f | **DONE 2026-12-23** (user asked; plan 73): the loaded world takes 11-12.5 ms a tick and keeps 58 ticks/s on the clock. The NPC walk answers in Rust the calls that need nothing from the host (`npc/update/nested.rs`; `TRS_NPC_NESTED=0` turns it off, needed with an older server exe) | done |
| 11e | **DONE 2026-12-23** (user; plan 73): smooth motion between ticks on displays above 60 Hz, **off by default** (`TRS_SMOOTH=1` or `SmoothMotion` in `config.json`; `smooth.rs`, client only) | done |

Not planned: a separate render thread (plan 65 lists it under step 11, `PLATFORM_ARCHITECTURE.md` §4.1 keeps drawing on the main thread).

### The world-phase framework (built in 10b-4, reused by later phases)

`world_time.rs` takes the world values in one `#[repr(C)]` record (`WorldTimeRecord`, 408 bytes, layout-checked by
`trs_world_time_layout`). Everything that belongs to another system is one **host operation**: Rust calls a single C#
function (`WorldTimeBridge.Op`) with an op code and two ints. The host copies the record into its world before the operation
and back after it, so a callee that changes a world value is seen at once. `Main.rand` is drawn through the host
(`RAND_NEXT`), which keeps vanilla's single random stream exact (plan 72 Q13). Consecutive managed calls with nothing
native between them are grouped into one operation, in vanilla's order. A C# exception in an operation is rethrown after
the native call returns.

### 10b-7 (decided and done)

The user chose to port 10b-7 now rather than fold it. Both lists (revenge markers, pressed plates) live in Rust; their managed
callers (NPC death and spawn, player movement, world load and save, the network, the snapshot) reach them through the bridges, and
will be re-wired again when 10b-8/9/10 move those callers.

## Rules for 10b (the user's decisions, 2026-12-20)

- **No build agents:** the main session does the work. Ask before reintroducing agents or using Opus for them.
- **Gate per sub-step:** build (Rust and the server and host C#, 0 errors), the unit tests, and a **smoke test** only (a
  short linked capture: the host starts, the native path runs, no failures, frames written). The identity runs, the
  capture pairs against vanilla and the full gate set run **once, at the end of 10b**.
- **Stop after each sub-step** and report. When a sub-step's data is owned by another family, ask whether to fold it (as
  10b-3b and 10b-4a part 3 were).
- **Scope:** (until 15b-12) port vanilla statement for statement, keep the order of `Main.rand` draws, change `server/` and `host/` only
  through `tools/rewriter` (each new mode idempotent, applied to both trees).

## What the 10b gate must cover (collected so far)

**The gate ran on 2026-12-25 (plan 75, "10b gate result").** The list stays as a record. What the result names as not covered is still open.

- Identity runs, default (`scratch-repro/verify.sh <batch> 3 1 3`, md5 `8e8957b8` x3) and with `RUST_LIVE=1 TILE_GRID_SHADOW=1`
  (same hash; it held after 10b-3a and 10b-4a part 1).
- Day/night capture pair without the pinned client clock (the captures set `TRS_TIME=12:00` and `TRS_LINKED_NOON`).
- Town NPC move-in compare against vanilla.
- A plate-and-wire capture pair, a revenge marker scenario, the world save round trip of the pressed plates.
- 10b-6: `[LEASHED]` line in the host log, a kite and a critter anchor with items (a section waking after the player returns), the world save round trip of an anchor's item; the entities are server-side only (no client draw yet).
- 10b-8 parts 1-3: wing, body and leg frames per tick against vanilla (`scratch-repro/visual/n10b8-player.script`: wings, rocket boots, cloud in a bottle).
- **Pending check, 10b-8 QuickBuff:** the native `QuickBuff` (entry 960) is unexercised on the linked host because the link carries no quick-buff input (`LinkedLocal.cs` 241 sends `QuickMount`, `QuickHeal`, `QuickMana` only); B does nothing natively or managed. Needs the user's OK for a quick-buff input bit, then `scratch-repro/visual/n10b8-quick.script` (potions 292 and 290, B, `pstate`) against vanilla. Quick mount (R) is checked: mounts natively, 0 failures.
- 10b-8 part 4: an underground torch-luck scene (the arena is above the surface line, so the native torch row scan did not run), the WoF tongue and the DD2 crystal purge against vanilla.
- 10b-8 GrabItems: the failure path (while entry 979 failed, nothing was picked up: the managed fallback did not run), a full inventory, the void vault and the gold ring against vanilla (`scratch-repro/visual/n10b8-grab.script` covers the plain case, equal to managed).
- 10b-10a: `NPC.HitEffect` native, the hits and deaths of each part's NPC types against vanilla (`scratch-repro/visual/n10b10a*-hit.script` compare native with `NATIVE_SIM=0` only); `daybreak` and the party hats have harness coverage but no smoke scene.
- (Not open, for reference) The one gore more in the HitEffect smoke with the native sim on (1,818 against 1,817) is Santa-NK1's (346) gore 517 at half life: `StrikeNPC` makes it in vanilla too, but with `NATIVE_SIM=0` that call sits outside the hit-feed window and is not sent. The native side is right.
- DONE 2026-12-23: projectile, NPC and tile dust and gore reach the linked client (plan 72 "Effects of projectiles and NPCs on the linked client"). For the gate: the arena against vanilla with them on; the boss and event effects were not looked at.
- Shimmer slime (676) and town slime (681): rainbow shader and moving colours fixed 2026-12-23, judged against vanilla (`tools/capture/rainbow.script`).
- Stuck glows on the linked host fixed 2026-12-23 (disco, master and mouse-text pulses, gFade, souls, demon torch, martian light, shimmer): judged against vanilla with `tools/capture/glows.script`. Not captured: the moss glow colours, items that use the disco colour.
- DONE 2026-12-23: the flame overlays (`DrawSingleTile_Flames`) of placed tiles: torches, candles, candelabras, chandeliers, lamps, lanterns, campfires, jars, timers and the like (`trs_world/src/draw/flames.rs`; style tables `flame_tables.rs` generated by `tools/gen-tile-flames.py [--check]`; scene `tools/capture/flames.script`, judged equal to vanilla except random jitter and the rainbow phase; candelabras, the style 0 chandelier, timers, cages and the other station glows not captured).
- DONE 2026-12-23: the particles placed tiles give off (`DrawTiles_EmitParticles`, herbs, living-tree and tree leaves, liquid drips, ceiling rubble): `trs_client/src/tile_particles.rs`, run once per effect tick from `effects.rs` into the client's dust and gore pools (at most 0.24 ms a tick). Scene `tools/capture/particles.script`, judged against vanilla: campfire smoke, torch, candle and lantern sparks, rubble. Not captured: herbs, leaves, drips, ores' glints, altars, furnaces, fog machines. Not ported: the `ParticleOrchestrator` spawns (flies over poo blocks and flowers, the rainbow boulder's glints); tile 718's rolls use luck 0.
- OPEN (found 2026-12-23): animated tiles stand still: nothing in the client steps `Main.tileFrame` and `tileFrameCounter` (`DrawEnv::tile_frame`; vanilla: `Main.AnimateTiles`), seen on the campfire, whose flame keeps one frame, and true of every tile that animates that way; the graveyard flame of tombstones (85) and the ready glow of the sundial and moondial (356, 663) are not drawn; the liquid sheets stay on their first animation frame (`ANIMATION_FRAME` in `trs_world/src/draw/liquid.rs`); the glow of tile 717 (`LavaLightA`) is plain white.
- (Not open, for reference) `Main.rand` parts between the native sim and `NATIVE_SIM=0` because deferred effects draw from their own stream (approved 2026-12-03). Compare with `SIM_EFFECTS=0`: then the 10b-10 smokes are equal draw for draw (plan 72 "10b-10c and 10b-10d status").
- 10b-12c/13/5: the housing page, banners, chat box and full map against vanilla pictures; a save on death with a real character file; a pylon teleport by a click on the full map; the native host's tick time in a loaded world (13-15 ms in captures since 11-0, plan 73; about 3 ms managed).
- The full arena, census, surface, forest, cave, death, dark and hover scenes, port against vanilla.

## How to work here

- **There is no C# game any more (15b-12, 2026-12-25).** `server/`, `host/`, `csharp/` and the rewriter are gone; text above and in the plans that names them
  is history. `server/` and `host/` were never in git: they are, with `csharp/` and `tools/` as they were, in `../terraria-reference/archive/csharp-host-2026-12-25.tar.zst`.
- **Build:** `cargo build --release -p trs_worldgen -p trs_game -p trs_client` (the capture script does not build).
- **Vanilla as the reference (`reference/`):** `recorder/` plays the ORIGINAL `TerrariaServer.exe` and writes its state (`tools/build-recorder.sh`; run by
  `tools/play-ticks.sh` (`MODE=1|2` client and server; `PARTS=wire` every message, `PARTS=receive PACKETS=<sent.bin>` what arrives: plan 76, 13-2), `life-calls.sh`, `game-calls.sh`, `file-state.sh`, `start-state.sh`, `record-tables.sh`); `worldgen/` dumps the world generator
  (`tools/worldgen-dump.sh`); `capture/` is the vanilla capture client (`tools/build-vanilla-capture.sh`, `tools/capture-vanilla.sh`); `fixtures/` are the
  lists the Rust tests read; `probes/` need only FNA. The translator (`tools/worldgen-translate/`) reads `pristine/` through `build-pristine/refs.rsp`.
- **Smoke test:** `SCRIPT_OVERRIDE=<absolute path> tools/capture-port.sh arena <out dir>`, then check `client.log` for
  `[WORLD-TIME]`, `native ... failed`, `Exception`, and count the frames. Scripts used in 10b live in
  `scratch-repro/visual/*.script` (gitignored); the capture-only script events are in `reference/capture/CensusEvents.cs`
  (`time T DAY [CHECK]` sets the clock and the town spawn counter).
- **Play it (the user):** `tools/run-native-preview.sh` (`KEEP=1`: play on with the last run's saves). No play session on the Rust host yet.
  Checklist `tools/PLAYTEST_10.md`.
- **Memory (2026-12-25):** a comparison (`game_play_check`) needs over 2 GB, a recording host about 0.7 GB, and `/tmp` is memory too. At most two at a time, inside `systemd-run --user --scope -p MemoryMax=8G ...`, output on disk: too many at once made the system close the Claude app.
- **Pitfalls met this session:** zsh stops a command when a glob matches nothing (`rm -f dir/*` on an empty folder);
  `grep` with an empty file name waits on standard input forever (guard log-name lookups); `#[derive(Default)]` stops at
  arrays of 32; never rebuild binaries while a capture runs; the capture pins the client clock to noon.

## Open items for the user (unchanged by 10b)

- **To check by playing:** the splash on resize, smooth movement (`[client] pace:` should say Vsync), audio
  (`TRS_AUDIO=1`, `--features audio`), `tools/PLAYTEST_9.md` parts B and C (they decide whether `TRS_INPUT=1` becomes the
  default).
- **Known visual differences** (plan 72, round 10, "Still open"): the interact icon's wand ammo, biome-torch hold style and
  item colour; three wire details; the surface scene's first frames darker than vanilla's; the black fade does not cover
  popups and is missing on the first spawn into the world; the hotbar hover text sits about 5 px off.
- **Owed from earlier steps:** the vanilla draw compares for the step 8 scenes; the `.map` and native-light checks;
  batteries and live senders for command kinds 11-22; plan 71's parity checklist; the smart cursor's move to the Rust
  lookup (paused, plan 70 "8c1 part 14").

## Rules a new agent must keep (summary)

- Never write the user's data (`~/.local/share/Terraria`) or the sandbox originals (`~/.cache/ref-sandbox-1`); work on copies
  (the write guard makes the host exit with code 97).
- Never hand-edit `rust/crates/trs_game/src/state/` or `rust/crates/trs_worldgen/src/generated/`: only through the translator. `pristine/` is read only.
- Commit locally with explicit paths; never push unless asked.
- Stop processes by PID, never `pkill -f`. Never edit a running `tools/*.sh` in place (new file, then move it over).
- The Bash tool runs zsh: write environment variables out on every command.
- Ask the user before every snapshot bump, new client-kept value, input bit or command kind.
- The project is a hobby on a budget: work cheaply, report usage only when asked.

## Disk and leftovers

- `scratch-repro/` holds the capture and run output (gitignored, over 13 GB; prune only with the user's OK);
  `runtime-slots/` about 1.1 GB; `rust/target/` about 17 GB.
- No game or server processes are left running; the tree is clean after the last commit.
