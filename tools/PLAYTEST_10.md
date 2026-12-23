# Step 10a click-through readiness (native client linked to the headless host)

Written 2026-12-19 (plan 72, "10a.14 status"). NOT RUN: nothing here starts until the user says so. This replaces the idea of a
managed-client play test: the C# windowed client is retired (10a.14). Mark each box `[x]` pass, `[F]` fail (note beside it), `[-]` not possible.

## Saves rule (read first)

- Runs only on scratch copies. `tools/run-native-preview.sh` copies `~/.cache/ref-sandbox-1` to `~/.cache/ref-sandbox-slots/preview` and
  points `TRS_SAVE_DIR` and `TRS_CONFIG` there, so config.json, `input profiles.json`, characters, worlds and the `.map` files are written in the copy.
- `TRS_ALLOW_REAL_SAVES` must NOT be set. With it unset, every Rust and C# writer refuses a path under `~/.local/share/Terraria` or the sandbox
  original (the host exits with code 97 at start if given such a save folder). Check: `env | grep TRS_ALLOW` prints nothing.
- Never run `trs_client` by hand without `TRS_SAVE_DIR`/`TRS_CONFIG` set to a scratch folder: the config read falls back to the real file (read only).

## A. Setup

- [ ] A1. Machine quiet (no game, oracle, probe or build running; `pgrep -a TerrariaServer` and `pgrep -a trs_client` empty).
- [ ] A2. Build: `cd rust && cargo build --release --workspace` (add `-p trs_client --features audio` for sound) and `tools/build-server.sh` (0 errors).
- [ ] A3. Content found (`TRS_CONTENT=<install or Content folder>` if not; `rust/target/release/trs-extract-assets` once otherwise).
- [ ] A4. Start: `tools/run-native-preview.sh` (world Kingdom_of_Hoodlums; `tools/run-native-preview.sh <file.wld>` for another world in the sandbox).
      Close the window to stop; the host exits with the client. The script sets `TRS_INPUT=1`.
- [ ] A5. Optional switches (put them in front of the command; the script passes the environment through):
      `TRS_AUDIO=1` (needs a build with `--features audio`), `TRS_DEBUG_SHEETS=1` (loading contact sheet and counter), `TRS_WINDOW=WxH`,
      `TRS_WINDOW_MODE=config` (apply the saved fullscreen), `TRS_LINK_FPS=0` (lock-step, uncapped host ticks; unset: the 60 Hz tick clock), `TRS_EXIT_AFTER_SECS=N`.
      The script sets `TRS_INPUT=1` itself (without it the character cannot move); `TRS_WINDOW` is read as `WxH`.

## B. What to look at (compare with your own vanilla install side by side)

- [ ] B1. Title screen: logo, menu entries, music (with audio), sun and clouds, the sub-menus. Settings, language list (English only), quit.
- [ ] B2. Character select: the list, the favourite star, rename, delete (a scratch copy, so fine), select, play.
- [ ] B3. World select: the list (name, size, mode, evil, last played), favourite, delete, play. World creation: expected gap, see D.
- [ ] B4. Play: the world draws, the player moves (A/D, Space, hotbar keys, mouse), tiles mine and place, the day clock runs.
- [ ] B5. Inventory: open and close (Esc/inventory key), drag, shift-click, favourite, trash, coins, ammo, armour, accessories, dyes, equipment page.
- [ ] B6. Chests: open one, move items, rename, quick stack, loot all, piggy bank and safe.
- [ ] B7. Crafting: the list, requirements text, craft, hold-to-craft, nearby chests count, guide.
- [ ] B8. Map: minimap, full map (M), zoom, pylon teleport; the discovered map is saved as `<world>.map` in the scratch copy on exit.
- [ ] B9. Bestiary: grid, filters, search, a unlocked entry's page.
- [ ] B10. Settings: Options > Save, graphics, audio sliders, Controls (rebind a key; it is saved in `input profiles.json` of the scratch copy at Save, and applies at the next start).
- [ ] B11. Saving: Save and Quit writes the character; after the run `ls ~/.cache/ref-sandbox-slots/preview` shows new mtimes and
      `~/.local/share/Terraria` and `~/.cache/ref-sandbox-1` are unchanged (compare mtimes or checksums taken before).
- [ ] B12. Also: emotes, achievements, Journey powers menu, NPC chat and shop, sign, death screen and respawn, chat is NOT expected (see D).
- [ ] B13. Frame rate: F10 shows fps; note the number (the CPU side measures about 1.4 ms draw plus a 6.5 ms host step per frame).

## C. Pass criteria

No crash or hang; no write outside the scratch copy; the host process is gone after closing (`pgrep -a TerrariaServer` empty); a `[client]` log line for
the controls profile file ("read" or "absent: the presets").

## D. Known gaps (from plan 72's owed lists; not failures)

- Character creation does not write a character (waits for 15b); world creation and world rename are the host's (step 15).
- Language: English tables only; the first-run language select is not wired.
- Chat send (8e2m) is deferred. The NPC choices (8e3e) are BUILT (10a.7: down-frame 0x88, kind 27 NPC_INTERACT, entry 921, CALL op 27): shop, hair, dresser and the other chat buttons appear and click; the sign choice is declined by the host.
- Kinds 20-27 (emote pick, power set, sacrifice, clear new-and-shiny, hotbar select, claim banner, quick stack, NPC interact) work under the linked local scope used by the preview; in real multiplayer they decline until step 13.
- Achievements complete and show their popup on the linked host (as single-player), but none persist: local save and load is 15b. The achievements-page click on a popup card only removes the card.
- Sign tile bubbles, popups and boss bars are fed by typed frames; their vanilla draw compares are owed, as are hair 2600-2605, dresser 2800-2813, NPC chat 2500+ and the death screen.
- Audio: nothing has been heard or compared with vanilla yet; the 10-minute soak is yours.
- The rebinding made in the Controls screen takes effect at the next start, not live.
- House banners wait for step 10b; the egui overlay is deferred; the on-screen keyboard, IME panel and gamepad link points are out of 1.0.
- No vanilla draw compare exists for the scenes after 8d2 and none for the menus; `TRS_INPUT` default is still off outside the preview script.
- The first host tick stalls about one second (Mono JIT); the first seconds after load are slower.
- Kinds 6, 7, 10, 11, 12 and others ran only under unit tests or declined live for lack of a fixture (plan 72, 10a.11 follow-up).
- The smart cursor's switch to the Rust lookup is paused (CLAUDE.md); see plan 70 "8c1 part 14".

## E. Sign-off

- [ ] E1. Every `[F]` has a note. E2. Rows marked `[-]` stay open. E3. No process left running. E4. The real saves were not written.
