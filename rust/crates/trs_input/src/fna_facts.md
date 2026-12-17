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
| Odd entries | Some keycode entries are characters and carry FIXME notes in the source: `'²'` to OemTilde, `'|'` OemPipe, `'+'` OemPlus, `'ø'` OemSemicolon, `'æ'` OemQuotes, `'é'` to None. `SDLK_LESS` (`<`) maps to OemBackslash. |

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
| Accumulation | SDL3: `INTERNAL_MouseWheel += wheel.y * 120` (float). SDL2: `preciseY * 120`. |
| Reported value | `MouseState.ScrollWheelValue` is `(int)` of the cumulative float, so a fraction stays in the float and is truncated when read (toward zero). Cumulative, not per frame. |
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
