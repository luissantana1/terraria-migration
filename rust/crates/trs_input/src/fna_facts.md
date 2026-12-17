# FNA input facts (plan 71, sub-step 9a0b, source read; reference only)

Written from the public source; nothing is copied. Measured values come from T2 (`csharp/spike/headless/FnaProbe.cs`),
which has not been run yet. Each value below is the source read; the probe prints the measured value next to it.

## Revision and licence

- Repository: github.com/FNA-XNA/FNA, commit `ee5f78df57d5f76fe48991ad99bff92b9eac2c91` (master, 2026-12-01).
- Files read (raw, that commit): `src/Input/Keyboard.cs`, `Mouse.cs`, `GamePad.cs`, `GamePadState.cs`,
  `GamePadThumbSticks.cs`, `GamePadTriggers.cs`, `Keys.cs` (values only), `TextInputEXT.cs`, `Game.cs` (`Tick`),
  `src/FNAPlatform/FNAPlatform.cs` (backend choice), `SDL2_FNAPlatform.cs` and `SDL3_FNAPlatform.cs` (event pump, key
  tables, wheel, gamepad read).
- Licence: Microsoft Public License (MS-PL). Taken from each file header ("Released under the Microsoft Public
  License"). The repository's `LICENSE` file was not fetched (the path returned 404).

## Which backend the game uses (correction to plan 71)

Plan 71 speaks of SDL2 in several places. The game does not use SDL2 by default:

- `FNAPlatform.cs` picks the SDL3 backend unless the environment variable `FNA_PLATFORM_BACKEND=SDL2` is set.
- The staged `terraria-reference/runtime/FNA.dll.config` maps `SDL3` to `libSDL3.so.0`; the staged `FNA.dll` contains
  `SDL3_FNAPlatform`.
- The machine has `/usr/lib/libSDL3.so.0` (SDL3 0.4.22 by its file name) and `/usr/lib/libSDL2-2.0.so.0`.
- The SDL3 header in `/usr/include/SDL3` is the reference for event layouts and constants below.

So T2 and the 9b tests must target SDL3. The SDL2 description below is kept for comparison, since the two backends
share the same key tables and the same gamepad and wheel code.

## Keyboard: SDL key to `Keys`

| Question | Source read (SDL3 backend; SDL2 identical in shape) |
|---|---|
| What FNA reads | Only the SDL key events (`KEY_DOWN`, `KEY_UP`), not `SDL_GetKeyboardState`. A down event adds the key to the pressed set if it is not already there; an up event removes it. |
| Default lookup | By the SDL keycode (the key symbol, `event.key.key`) through `INTERNAL_keyMap`. |
| Scancode mode | Environment variable `FNA_KEYBOARD_USE_SCANCODES=1`, read once when the platform class loads. Then the scancode (`event.key.scancode`) is looked up in `INTERNAL_scanMap`. |
| Unmapped key | `Keys.None`, plus a logged warning. There is no fallback to the key position in keycode mode. |
| Reverse lookup (`GetKeyFromScancode`) | Keycode mode: scancode to keycode (`SDL_GetKeyFromScancode`, no modifiers), then the keycode map. |
| Layout hint | FNA sets no keyboard layout hint. SDL's own `SDL_KEYCODE_OPTIONS` hint decides the keycodes. Its header default is `french_numbers,latin_letters`: letter keys give Latin letters on non-Latin layouts, and the AZERTY number row gives digits. |
| Odd entries | Some keycode entries are characters and carry FIXME notes in the source: `'²'` to OemTilde, `'|'` OemPipe, `'+'` OemPlus, `'ø'` OemSemicolon, `'æ'` OemQuotes, `'é'` to None. `SDLK_LESS` (`<`) maps to OemBackslash in the source but is ABSENT from the installed DLL (measured, see the section at the end). |

**Decision D2 (plan 71), checked against the source:**
- Option (a), "map by key symbol", is FNA's default. The source confirms it.
- The "scancode fallback for non-Latin layouts" is not FNA behaviour: FNA gives `Keys.None` for an unmapped keycode.
  Vanilla on FNA therefore does not work for keys whose symbol is not in the table, except through SDL's
  `latin_letters` option, which already maps the letter keys. If the fallback is built, it is a difference from vanilla
  and must be announced.

## Key repeat and text input

| Question | Source read |
|---|---|
| Repeat events | A `KEY_DOWN` with the repeat flag does not change the keyboard state. |
| Text from repeats | For the keys in `TextInputBindings` (Home, End, Backspace, Tab, Enter, Delete) the repeat emits the control character again (2, 3, 8, 9, 13, 127). Ctrl+V emits character 22 (paste) and sets the suppression flag. Arrow keys emit no text. |
| Repeat rate | Not set by FNA. Comes from the OS and SDL. Synthetic events cannot measure it (the probe marks it as not measurable). |
| Text events | `TEXT_INPUT` (UTF-8) is decoded to UTF-16 and each char goes to `TextInputEXT.TextInput`, an `Action<char>` event. Suppressed while the Ctrl+V suppression flag is set. |
| Composition | `TEXT_EDITING` is a separate branch and is not forwarded as text. Its body was not read in full. |

## Mouse wheel

| Question | Source read |
|---|---|
| Accumulation | Source: `INTERNAL_MouseWheel += wheel.y * 120` (float). **Measured on the installed DLL: each event adds `(int)y * 120`** (see the end section). |
| Reported value | `MouseState.ScrollWheelValue` is the cumulative sum. Measured: a fraction of a notch adds nothing (0.5 adds 0, -0.5 adds 0, 2.5 adds 240). |
| Units | 120 per notch (`WHEEL_DELTA`). |
| Event field | SDL3's event also carries `integer_y` (whole ticks, SDL 3.2.12 and later). FNA reads the float `y`, not `integer_y`. |

## Gamepad: dead zones and triggers

Constants (`GamePad.cs`, shared by both backends):

| Constant | Value (`raw / 32768` or `/ 255`) | Used for |
|---|---|---|
| `LeftDeadZone` | 7849 / 32768 = 0.239532 | left stick |
| `RightDeadZone` | 8689 / 32768 = 0.265167 | right stick |
| `TriggerThreshold` | 30 / 255 = 0.117647 | triggers (see below) |

Raw axis scale: each stick axis is the SDL raw value divided by 32767 (Y inverted: divided by -32767); each trigger is
the raw value divided by 32767 (0 to 1).

Modes (`GamePad.GetState(index)` uses `IndependentAxes`):

| Mode | Shape (source read) |
|---|---|
| `None` | No dead zone on the sticks (the switch case breaks). Triggers are only clamped to 0 to 1. |
| `IndependentAxes` | Per axis: `|v| <= dz` gives 0; otherwise `sign(v) * (|v| - dz) / (1 - dz)`. Max value 1.0 at `v = 1`. |
| `Circular` | On the vector: length `L <= dz` gives (0, 0); otherwise the vector scaled by `((L - dz) / (1 - dz)) / L`. Then any vector with squared length above 1 is normalised. |

Triggers in `None` mode are not dead-zoned; in the other two modes they are rescaled with `TriggerThreshold` the same way
as one axis.

Button bits (`GamePadState` constructor), which apply in every mode:
- `LeftTrigger` / `RightTrigger` are set when the **processed** trigger value is above `TriggerThreshold` (0.117647).
- A stick direction bit is set when the **processed** stick component is above that stick's dead zone.

Quirk (from the source, measure with T2): the processed value is tested against the dead zone a second time. In
`IndependentAxes` mode a raw stick value must exceed about 0.4217 (left) or 0.4600 (right) before its direction bit is
set, even though the stick already moves from 0.2395 (left) and 0.2652 (right). Triggers: a raw value must exceed
about 0.2215 before the trigger bit is set. These are the thresholds where `2dz - dz^2` is reached.

Button mapping (SDL3 backend): `A` = SDL South, `B` = East, `X` = West, `Y` = North; `Back` = Back; `BigButton` and
`Misc1EXT` = Misc1 (guarded by the controller's big-button capability); `Start` = Start; stick clicks, shoulders, D-pad
as the names say; paddles 1 to 4 = right paddle 1, left paddle 1, right paddle 2, left paddle 2; `TouchPadEXT` =
Touchpad. The SDL2 backend uses the same buttons with the SDL2 names (A = A, B = B, and so on).

## Focus

- `WINDOW_FOCUS_LOST` sets `game.IsActive = false` (SDL3 and SDL2). The source read does not clear the pressed keys or
  the gamepad state there. A key held across focus loss therefore stays pressed in FNA until its key-up event
  arrives. Plan 71 (9b1) assumes release on focus loss; that is a difference to decide, and T2 measures it.

## Game tick (for the probe)

- `Game.Tick()` is public and calls `FNAPlatform.PollEvents` before `Update`. With `IsFixedTimeStep` false it does not
  sleep. A probe can push events, call `Tick()`, and read `Keyboard`, `Mouse` and `GamePad` state.
- `Game()` creates the window through `FNAPlatform.CreateWindow`. Whether `Tick` needs a graphics device was not read
  in full; T2 reports the exception if it does.

## Open for T2 (not measured yet)

1. The key table for both modes (keycode and scancode) and the layout hint, on SDL3.
2. Dead zones in all three modes, the trigger threshold and the second dead-zone test on the button bits.
3. The wheel steps (1, 0.5, 0.5, -1 gives 120, 180, 240, 120 if the source read is right).
4. Repeat: text output and key state. The rate cannot be measured with synthetic events.
5. Keys held across focus loss.
6. Whether `FNA.dll` on this machine (md5 `abb3ef45...`) matches commit `ee5f78d`. T2 prints the SDL version it runs on.

## Gamepad slots, hot-plug, big button, focus (9b3 read, 2026-12-17)

Source: FNA `src/FNAPlatform/SDL3_FNAPlatform.cs` at the same revision (`ee5f78df`), read as reference only through a
summary fetch (own words, no copy). Functions: `PollEvents` (ADDED and REMOVED), `ProgramInit` (drains pending adds),
`INTERNAL_AddInstance`, `INTERNAL_RemoveInstance`, `GetGamePadState`. Not yet measured by T2.

- **Slots.** Four slots (`GamePad.GAMEPAD_COUNT`). A device takes the first empty slot in connect order; the instance id
  maps to the slot; a second add of an id already present is released as a duplicate; a fifth device is ignored until a
  slot is free. Removal closes the device, clears the slot and its state, and frees it; the next connect takes the
  lowest free slot. `ProgramInit` adds the devices attached before the game starts.
- **Scaling.** Sticks and triggers: raw SDL value divided by 32767; the stick Y divided by -32767. No clamp in
  `GetGamePadState` (the dead zone constructors do the shaping). Clamping to 0..1 appears only in the vibration calls.
- **Big button.** `INTERNAL_AddInstance` sets `HasBigButton` only for vendor 0x045e, product 0x02a0. `Buttons.BigButton`
  is set only with that flag and Misc1 pressed; `Misc1EXT` is set with Misc1 regardless.
- **Focus.** Losing focus does NOT disconnect a pad or clear its slot. `ProgramInit` sets
  `SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS` to "1" unless the user set it, so pads keep reporting in the background.

The port (9b3, `trs_platform/src/gamepad.rs`): the same slot rule; the big-button pair as above; the background hint as
above; the vanilla block and focus rules (`Main.SettingBlockGamepadsEntirely`, `FocusHelper.AllowInputProcessingForGamepad`)
are applied by the caller's flags in `GamepadSlots::snapshot`.

## Measured on the installed DLL (probe run B, 2026-12-17)

Tools: `tools/build-fna-probe.sh` (T2) and `tools/gen-input-tables.sh` (reflection cross-check). The game's own Mono host
(`runtime/Terraria.bin.x86_64`, run on a scratch copy as `<Name>.bin.x86_64` with the exe of the same base name, the
`tools/gen-culture-collation.sh` pattern) with `SDL_VIDEO_DRIVER=offscreen` (SDL3 names; `SDL_VIDEODRIVER` is SDL2's)
and `SDL_AUDIO_DRIVER=dummy`. The dummy video driver has no GPU, so FNA3D's SDL_GPU/Vulkan path fails there; offscreen works.
FNA: `FNA.dll` of the game's runtime, SDL 3.4.11 (`sdl=3004011`), backend SDL3. Both layouts run (keycode and scancode).

**Which FNA is in the game.** The installed `FNA.dll` is NOT exactly revision ee5f78d in one table: its `INTERNAL_keyMap`
differs in four entries (below). The Keys names and values and the ButtonState and Buttons tables agree with the source.
The DLL is the truth (vanilla runs it), so `xna_gen.rs` now follows the DLL (`tools/gen-input-tables.py`,
`DLL_KEYMAP_REMOVE` and `DLL_KEYMAP_SET`, checked by `--dll-dump`).

| Item | Source read (ee5f78d) | Measured (installed DLL) | Decision |
|---|---|---|---|
| Keycode `SDLK_LESS` (0x3C) | OemBackslash | none (`KEY/SCANCODE MISSING ... 60` in the DLL log) | DLL: removed from the table |
| Keycode `SDLK_MUTE` (0x4000007F) | VolumeMute | not in the DLL's map | DLL: removed |
| Keycode `SDLK_KP_PERIOD` (0x40000063) | Decimal | OemPeriod | DLL: OemPeriod |
| Keycode `SDLK_KP_DECIMAL` (0x400000DC) | no entry | Decimal | DLL: added |
| Wheel, one event with y | `y * 120` float | `(int)y * 120`: 1 -> 120, 0.5 -> 0, 2.5 -> 240, -0.5 -> 0, -1 -> -120 | port: per-event truncation (`trs_platform/src/input.rs`) |
| Left trigger, raw axis v | `v / 32767`, dead zone and bit | SDL maps the joystick trigger axis to (v + 32768) / 2 before FNA reads it (raw 0 reads as 0.5); FNA then applies its own rule to that value (measured for raw 3000, 6000, 16384) | no FNA difference; the probe's source column now applies SDL's mapping |
| Stick direction bit, raw 9830 (0.300), 13000 (0.397), 14000 (0.427) | set only above the second dead zone | clear, clear, set (the double dead zone, as the source read) | agrees |
| Stick dead zones (independent, circular, none) | source formulas | agree at raw 0, 4000, 9830, 16384, 32767 | agrees |
| Key repeat (Backspace) | repeat gives text 8 (U+0008) and no key change | agrees (text U+0008 on press and repeat; pressed=Back) | agrees |
| Key held across focus loss | stays pressed | stays pressed | agrees (synthetic events) |
| Key held across loss and regain | stays pressed | stays pressed | agrees (synthetic events) |
| Second virtual pad | takes the second slot (PlayerIndex.Two) | connected in Two | agrees |
| Scancode layout (`FNA_KEYBOARD_USE_SCANCODES=1`, azerty row) | scancode 20 gives Q | Q | agrees (D2 keeps keycode mode; scancode not ported) |
| Big-button vendor/product pair (0x045e, 0x02a0) | source | NOT MEASURED: SDL's virtual pad mapping has no misc1 entry, so Misc1 cannot be pressed on a virtual pad; needs a real pad with the Misc1 button (the user's go) | open |

**Stuck keys across focus loss (9b1 gap 2).** The synthetic test shows FNA's own rule (no key event, no release). In
SDL itself, losing keyboard focus is believed to reset the keyboard state and send key-up events for the held keys
(SDL's keyboard focus code; not verified here and not measured); if so, on a real window the keys are released by SDL's
events before FNA sees anything. That is the expected path; the collector's rule is kept as FNA's.
A real window focus test is the user's check.

