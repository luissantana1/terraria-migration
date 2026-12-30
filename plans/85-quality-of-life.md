# Plan 85: Quality of Life (the port's own options)

Asked for by the user on 2026-12-30: a page under the settings with options to switch on and off. **All are off at first, and the game is vanilla's then.**

| Option | What it does | How it was read, where the request left it open |
|---|---|---|
| Fast Housing | Townspeople are put home at any time of the day | As vanilla does at night: only while neither they nor their house is on somebody's screen |
| Fast Recall | Recall potion, potion of return, magic and ice mirror, phones, conches work at once | The use starts one tick before its effect and ends after it |
| No Tombstones | None from players or townspeople | |
| Lasting Potions | Nothing that is drunk or eaten is used up, and its effect does not run out while one is carried | It has to be drunk once; one is enough; dying or a right click ends it as in vanilla. Potion sickness stays |
| ... from the Piggy Bank | Those in the piggy bank count too, for quick heal, mana and buff as well | Cannot be switched on without the one before |
| Informational Bank Items | Watches, compass, depth meter, radar, phones and the wire and ruler displays work from the piggy bank | What does something (paint sprayer, encumbering stone, guides to friendship, lucky clover) does not |
| Stack All Items | Things of one kind stack whatever their modifiers are | Vanilla (1.4.5) stacks everything to 9999 already, only not with different modifiers, so that is the limit it lifts; the whole stack gets the better modifier. Items of mods with a limit of their own go to 9999 too. Coins stay at 100 |
| Hotbar Swap (user, 2026-12-30, after the ten) | In the open inventory, a chest or a personal storage, the key of a hotbar slot swaps that slot with the item under the pointer | Of one kind, the hotbar's stack is filled first. Over an empty slot, in shops and on what is worn the key chooses the slot as in vanilla. Nothing moves while an item is in use or in the hand, or while something is written |
| Item Magnet | Items come from 25 tiles farther (5 to 100) | |
| Faster Trees and Herbs | Saplings and herbs grow at their first chance instead of one of 5 to 50 | Ripening stays with the time and weather of the herb |
| Vein Mining | With the key held (~ at first), the whole vein follows | Most tiles, diagonal, and the list of tiles can be changed. With the key of Add or Remove Tile held (~ at first too) a right click on a tile puts it into the list or takes it out, and the chat says so; the click does nothing else then. Our own code, not the mod's |

## How it is built

- `trs_game/src/quality.toml` says the options in the form of a mod's `settings.toml`; `Loaded::settings()` and `keys()` have them after those of the mods, in games without mods too. So the page,
  the search, the list of tiles, the key and the saving are those of Mod Settings (`trs_client/src/menu_client/mods.rs`, `quality_page`). They are kept in `Mods/settings.txt` beside the saves,
  the same for games with mods and without.
- `trs_game/src/quality.rs` does them. Vanilla's code asks there through the hooks at the end of `Host.ModHooks` (`tools/worldgen-translate/ModSource.cs`, last rules).
- **Hotbar Swap:** the window sends the slot under the pointer with the key (command 31: context, slot, hotbar slot; approved by the user); the game swaps, or with the option off
  chooses the slot (`quality::hotbar_swap`, `commands.rs`). A chest is told to the server with vanilla's message 32; checked with two players: `TRS_PAIR_SAVES=<folder with
  Mods/settings.txt> game_pair_check work`. By script: `tools/capture/hotbar-swap.script`.
- **The link, for the ten:** nothing new was added. The vein key goes with the keys of mods (action 11), so the frame of mods (0x9A) is now sent without mods too, with this key.
- **The keys** are in the Controls menu too, under Quality of Life, in games without mods as well (`MenuClient::mod_keys`).
- **Online:** housing, tombstones, stacks, magnet and growth are the server's (`shared`): it tells them to those who join. The others are each player's own.
- Title: Settings, Quality of Life, one row above Back. In a world: the settings window, under Controls.
- **Set while a world runs:** the window is a program of its own beside the one that plays (`trs_client`, `trs_host`), so the game looks at `Mods/settings.txt` four times a second
  (`settings::tick`). Before 2026-12-30 it only noticed what its own program saved: the settings of mods set in a world counted from the next time it was entered. A server
  (`trs_server`, Host & Play too) still reads them only when it starts.
- Tests: `trs_game/tests/quality.rs`, each option off and on.
- In the real game by script: `tools/capture/quality.script` (vein mining without and with the key, potions, recall; with the options on beforehand) and `quality-live.script` (the magnet
  switched on in the world, then a gold bar 15 tiles away).  `vein-tile.script`: the key for the list, and the Controls menu. Not looked at there: fast housing, tombstones, bank items, stacks, growth, and all of it online.
