# Step 9 play test (input layer), script for the quiet machine

Written 2026-12-17 (plan 71, "9f2 status" and "Step 9 close-out"). NOT RUN. Nothing here starts until the user says so.
Mark each box `[x]` pass, `[F]` fail (write the note beside it), `[-]` not possible yet (the tooling is missing; the row
says what is missing).

## Read this first: what can be run today

- The native client has an input harness (`TRS_INPUT=1`, plan 71 `## 9f1 status`, `rust/crates/trs_client/src/input_harness.rs`).
  It reads the real window events through `RawInputCollector` (9b1), the gamepad through the SDL3 glue (9b3), runs the
  input layer (9a) and the controls (`controls_from_triggers`, 9f1), and prints one dump line per frame to stdout.
  It does NOT drive the UI: `main.rs` has no layer driver, no link navigator call per frame and no click router call
  (that is step 10a). So every page, rebinding screen, radial and lock-on row in part C is `[-]` today; part B is the
  part you can run now.
- The keyboard handler of the old client stays the default path. `TRS_INPUT=1` is the only switch.
- Vanilla reference for a side-by-side look: your own vanilla install (the your own vanilla install (retired in 10a.14: the managed client is gone; compare against your own vanilla install) managed client was retired in 10a.14; runs on a copy of
  `~/.cache/ref-sandbox-1`; never `PLAYTEST_SAVES=real`).

## Saves rule

Use only temp copies. Never `~/.local/share/Terraria` and never `~/.cache/ref-sandbox-1`. The profile file is used as a
COPY through `TRS_INPUT_PROFILES=<dir>` (the harness reads `input profiles.json` from that folder). The real file is
never named in a command.

```
T=$(mktemp -d /tmp/trs-playtest9.XXXXXX)
cp ~/.local/share/Terraria/input\ profiles.json "$T/input profiles.json"   # a COPY only (read it, never run against the original)
```

The sandbox world is dry (no water). Keep `config.json` in the copy folder too (`TRS_CONFIG=$T/config.json`).

## A. Setup (all boxes before part B)

- [ ] A1. Machine quiet: no game, oracle, probe or build running. A keyboard, a mouse and (for part C) a real Xbox-style
      controller plugged in before the start. Write down the pad model and its USB vendor and product ids
      (`lsusb`), since the big-button check depends on them.
- [ ] A2. Build: `cd rust && cargo build --release -p trs_client` (add `--features audio` only if the audio check runs too).
- [ ] A3. Start the input harness on the copy:
      `cd rust && TRS_INPUT=1 TRS_INPUT_PROFILES="$T" TRS_CONFIG="$T/config.json" ./target/release/trs_client`
      Expect a dump line per frame on stdout. A missing `TRS_INPUT` prints nothing from the harness: fail A3.
- [ ] A4. Optional record of the raw script for a later comparison: add `TRS_INPUT_RECORD="$T/script.tsv"`. Add
      `TRS_INPUT_WORDS=1` to append the control words to each line. Keep both files; they are the evidence for any `[F]`.
- [ ] A5. After the run, check the profile copy only: `diff` the copy against a second copy taken before the run. The
      profile file is written at the settings save point only (Options > Save, or the controls screen's save); a run
      with no settings change must leave the copy as it was.

## B. Input you can check today (harness, no UI)

For each row, the dump line of the frame shows the trigger that should be set (`MouseLeft`, `Left`, `Jump` and so on, by
name) and the mouse, scroll and stick fields. Compare with what the key or button did.

- [ ] B1. Keyboard movement: hold `A` (Left), `D` (Right), `W` (Up), `S` (Down), `Space` (Jump): each trigger is set on the
      frames the key is held and cleared after release. Release the key within one frame: one frame set, no stuck bit.
- [ ] B2. Hotbar keys `1` to `0`: the hotbar trigger for each number is set once per press (not repeated while held,
      except as the key repeat of B6 says).
- [ ] B3. Mouse buttons: left and right click set `MouseLeft` / `MouseRight` while held; press edge and release edge
      appear once each (JustPressed, JustReleased fields). Middle and the two side buttons (`Mouse3`, `Mouse4`, `Mouse5`)
      if the mouse has them.
- [ ] B4. Mouse position: moving the mouse moves `MouseX` / `MouseY` in game pixels. The first event sets the position
      (the first position before any event is (0, 0), an accepted difference). No OS cursor is drawn by the port: the
      OS cursor is hidden in the window (vanilla draws its own).
- [ ] B5. Wheel: each notch changes the scroll delta by one notch (120 units, the port passes whole notches), up and
      down. A smooth touchpad wheel moves in whole notches on this FNA build (measured, plan 71 `## Probe run B status`).
      Note whether the hotbar scroll (the wheel over the hotbar) moves the selected slot one slot per notch.
- [ ] B6. Key repeat: hold `Backspace` in any text box (part C) or a held hotbar key: the repeat rate matches the OS
      setting and is not faster than the vanilla reference run. This is not measured by synthetic events (plan 71):
      the first real measurement is this row.
- [ ] B7. Text input: type `Hello`, then a multi-byte character (for example `é`, `ß`, or a CJK character), then
      Backspace and Delete. Text input is on only while a text box has focus (the harness has no text box: `[-]` for
      the text box part; the dump field `WritingText` must stay 0 in the harness).
- [ ] B8. Window hotkeys, each pressed once, each with the expected effect:
      - F10: the frame rate display toggles (on, then off).
      - F11: the interface hides and shows (decision 19). Check the dump line `UIHidden`-style field if present.
      - Alt+Enter: window and fullscreen toggle, and back.
      - Not ported (decision 15): F7, F8 and Shift+F9 must do nothing. Press each once and note any reaction.
- [ ] B9. Focus loss with keys held (the open question of plan 71 `## Probe run B status`, "real-window focus loss"):
      hold `D` (Right), Alt+Tab to another window while still holding it, release `D` in that window, Alt+Tab back.
      Record for the trigger `Right`: (a) still set after the switch back: keys are NOT force-released (the vanilla rule,
      decision 2026-12-17); (b) cleared at the switch: SDL3 sent key-up events on focus loss; (c) stuck after the switch
      back and never cleared: a defect, `[F]`. Record which of (a), (b), (c) happened. This decides whether plan 71's
      focus rule needs a change.
- [ ] B10. Stick and trigger dead zones (a real pad, part C): the double dead zone is vanilla's (a raw left stick must exceed
      about 0.42, a right stick about 0.46, a trigger about 0.22 before its direction bit sets). Sweep slowly: the bit
      switches on and off at those values, not earlier.

## C. Gamepad (a real pad; the big-button check needs the user's controller)

- [ ] C1. The pad is the first connected of four (plug a second pad: the first one stays active; unplug the first: the
      second takes over). `UsingGamepad` in the dump flips to 1 on the first button press.
- [ ] C2. Every face button, the shoulders, the triggers and the two sticks set their triggers as the default preset says
      (the preset is the one the profile holds: check `Gamepad` bindings in the copy).
- [ ] C3. Big-button `Misc1` on the pad (the Xbox button, vendor 0x045e, product 0x02a0 in the probe): press it and note
      which trigger changes, if any. The virtual pad of the probe has no Misc1 entry, so this is the first real measurement.
- [ ] C4. D-pad snap and radial menu (Options > Controls, or the profile's `DpadLayout`): the snap toggles and the radial
      selection bits follow the profile values in the dump.
- [ ] C5. Pad hot-plug (D8): unplug while the game runs; the game stays up; plug it back in; input resumes without a
      restart.
- [ ] C6. Vibration: none (decision 5). Confirm no rumble on any action.

## D. Screens and pages (all `[-]` until step 10a wires the layer driver)

Missing tooling for every row: a per-frame layer driver in `trs_client` (the link navigator update, the click router,
the senders, the page draws with their link point outs). Step 10a owns it. Once it exists, run each row and tick:
[ ] the highlighted point is the one vanilla highlights, [ ] the stick moves to the same neighbour as vanilla,
[ ] the page change (bumper or the page keys) lands on the same page, [ ] the instruction line at the bottom matches.

- [ ] D1. Inventory (page 0), coins (1), ammo (2), armour (3), equipment (7), tabs (8), PvP (16), info accessories (17),
      builder accessories (18), buffs (19), display doll (20), hat rack (21).
- [ ] D2. Chest (4), NPC shop (13), reforge (5), NPC housing and banners (6), craft small (9), craft big (10), hair (11, 12),
      cloth (14, 15), banner claiming (22, 23), new crafting (24). Quick craft stays managed until step 10b (decision of
      the 9f1 checkpoint): on the quick craft button the managed path runs and the native click does not.
- [ ] D3. Main menu (1000), NPC chat (1003), in-game options (1001, 1002), fancy UI (1004), creative menu (1005).
- [ ] D4. Character creation, character select, world select, world creation (and its advanced and secret seeds list),
      world load squiggle.
- [ ] D5. Controls screen (1000 to 1008 sliders, the rebinding lock): listen for a bind, press a key or a button, the
      binding changes; Escape cancels the listen; a conflicting key resets the emptied binds (vanilla's rule).
- [ ] D6. Bestiary (grid, filters, sort, search, pages), emotes menu (groups, a pick plays the emote), achievements list.

## E. Rebinding, profiles and lock-on (part of part D until 10a)

- [ ] E1. Rebind one key on Keyboard and one button on Gamepad: the new binding takes effect the next frame; the copy's
      profile file gets it at the settings save point, not before (the file's modification time moves only then).
- [ ] E2. Profile switch: each of the four presets and the Custom profile; the bindings change to the preset's list.
- [ ] E3. Reset to defaults (gameplay, hotbar, map, gamepad groups): only the chosen group changes.
- [ ] E4. Dead zone, hold time and inventory-move sliders: the value shown equals the value in the dump after the save.
- [ ] E5. Lock-on: enter a fight, enable lock-on (the trigger the profile binds to it), target switches with the cycle key
      and with the stick. Compare the chosen target with the vanilla reference at the same moment (the vanilla difference
      is in plan 71 `## Step 9 close-out`: a null target at `LockOnHelper.cs` 168 does not crash).
- [ ] E6. Radials: hold the hotbar radial key on a pad (hold time from the profile slider) and on the keyboard; the radial
      opens after the hold time, the selection follows the stick, and the release selects the item.

## F. Sign-off

- [ ] F1. Every `[F]` has a note and the dump lines (or the `TRS_INPUT_RECORD` script) that show it.
- [ ] F2. Any row marked `[-]` stays open; it is not a pass.
- [ ] F3. The profile copy and the real profile file are checked (A5): the real file was not written by the run.
- [ ] F4. Processes: none left running (`pgrep -a trs_client` empty).
