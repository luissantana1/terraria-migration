# Plan 71: input layer (platform step 9)

`PLATFORM_ARCHITECTURE.md` §5 (platform layer, input), §10 (mod-readiness) and §11 step 9. Rule for all of it
(`VALIDATION_RULES.md`): the same input gives the same gameplay and the same visuals as vanilla, except the user's
decisions and the announced engine-design differences. Written 2026-12-17, PLAN ONLY: no code, no run, no build by this
document. Numbers are `wc -l` of `pristine/Terraria/` on 2026-12-17; Rust numbers are estimates, rechecked when a stop
starts.

Decided by the user (binding):
- 1.0 keeps vanilla's feel (§5, "Our difference"): vanilla's input semantics (`PlayerInput`, `TriggersSet`, smart
  cursor, quick actions, gamepad UI navigation, the `delayUseItem` focus rule) are ported as the binding and action
  layer. SDL only supplies raw events (§5). No SDL type leaves `trs_platform`.
- The settings files keep vanilla's names, keys and format, so the user's settings carry over: Rust reads and writes
  `config.json` and `input profiles.json` (plan 70 decision 130, G11). Rebinding is step 9 (decisions 127, 130).
- Plain text boxes take OS text; the composition string is empty; `HandleIME` and the candidate panel are not ported;
  the on-screen keyboard (`UIVirtualKeyboard`) is dropped from 1.0 and reopens at step 9 or 14 (decision 127).
- The gamepad link points (every `SetupGamepadPoints` block, parts 8g2j, 8g3i, 8g4f, 8g6d, 8g7f, 8g8h gamepad) moved to
  step 9 (decision 127).
- No Steam and no social features (memory "no Steam, private project"). Steam Input and the Steam Deck mode
  (`PlayerInput.UseSteamDeckIfPossible`) are out.
- UI actions that change the simulation are commands on the local player's channel (plan 70, §3). Every snapshot bump,
  new input bit or new client-kept value needs the user's OK first (`CLAUDE.md`).
- Big steps are split into stops. After each sub-step: a status section, a Handoff and a local commit; the next one
  starts only when the user says so.

**Answered by the user 2026-12-17 (questions menu, via the parent session; binding):**
- **D1:** "Full port, make sub steps for each step when the work is big": option (a), the gamepad UI is ported in full
  (all 31 pages and the screen blocks), staged last; every stop that is big is split into sub-steps (see "Sub-step splits"
  below; the split table replaces the big rows of the family tables). The plan is finished by the coordinating session
  itself, not by a subagent.
- **D10:** "Yes, add bits 17 and 18": `requests` bit 17 `REQ_MOUSE_INTERFACE` and bit 18 `REQ_BLOCK_MOUSE` are approved
  as new input bits (vanilla's `mouseInterface` and `blockMouse`); the sim's three `mouse_interface` gates read bit 17.
- **D16:** "Approve op 14": CALL op 14 `SLOT_FX_REFORGE_APPLY` was already approved (plan 70 decision 90, 2026-12-15) and
  kind 12 confirmed (decision 92); the user confirmed it again. 9e2 needs no further answer.
- **D2-D9, D11-D15:** "Approve all": the recommended answers as written in "Decisions for the user" (key symbol mapping as FNA does
  (NO scancode fallback: superseded 2026-12-17, see `## Answers after the FNA read`); no Steam Input or Deck mode; committed text only, no inline composition; no
  rumble; SDL's default touch-to-mouse; vanilla's presets on every OS; vanilla's hot-plug rule; D9 hybrid link tables;
  the dependency order; a new `trs_input` crate with a hand-written JSON reader and writer; the shared `input profiles.json`
  path with copies in development; the `Keys` and `Buttons` name tables committed; F10, F11 and Alt+Enter ported, F7, F8
  and Shift+F9 not).
- **FNA source:** agents may read the public FNA and SDL2/SDL3 source on the web as reference only (nothing copied, no new
  dependency; FNA is MS-PL), to settle the key mapping, the thumbstick and trigger dead zones, the wheel units and key repeat.
  T2 (the FNA behaviour probe) stays as the measurement on the installed `FNA.dll`; where the source read and T2 agree, the
  value is taken; where they differ, the user is told.

**Done when** (§11 says "play tests drive the new client"; the native client has no sim loop and no UI driver until
10a, so the plan states it in two parts, see Decision D1):
1. Every sub-step below is built and compiles (`cargo build --release --workspace`, `cargo test --release` for the
   crates it touches; the C# builds with 0 errors where a rewriter mode or a probe was added).
2. The input path is equal to vanilla's on scripted raw-input logs: for each tick the trigger sets, the input mode, the
   mouse, the thumbsticks, the scroll delta and the bits the sim takes equal vanilla's dump (checks named per
   sub-step; the probes are new tooling, listed in "Tooling the checks need").
3. A client harness (`TRS_INPUT=1`, as `TRS_AUDIO=1` was for step 8) runs real SDL events through the layer and logs
   the resulting state, on the real window and on the SDL dummy driver with synthetic events and a virtual joystick.
4. `tools/PLAYTEST_9.md` exists (keyboard, mouse, controller, rebinding, text). It is run by the user when 10a wires the
   client to the sim and the layer driver.

**Validation (since 2026-12-15):** a sub-step only has to compile; the full gate set runs for a major change (shared code,
a snapshot bump, a wire-format or input change; ask if unsure). The checks named below are written with the sub-step and
run when the user says so (memory "port now, validate later").

## Context (measured 2026-12-17)

| What | Where | Files | Lines (C#) |
|---|---|---|---|
| `GameInput` (all) | `GameInput/` | 11 | 6,289: `PlayerInput` 2,576, `TriggersSet` 945, `LockOnHelper` 538, `PlayerInputProfile` 367, `TriggerNames` 124, `KeyConfiguration` 94, `SmartSelectGamepadPointer` 68, `TriggersPack` 43, `PresetProfiles` 10, `InputMode` 10, `CursorMode` 7 |
| Gamepad UI navigation | `UI/Gamepad/` | 6 | 1,507: `UILinkPointNavigator` 596, `GamepadPointID` 510, `UILinkPage` 169, `GamepadMainMenuHandler` 107, `GamepadPageID` 68, `UILinkPoint` 57 |
| Link pages and helpers | `Initializers/UILinksInitializer.cs` | 1 | 2,578: `Load` 105-2071 registers 31 pages; helpers 2072-2578 |
| Gamepad parts of the 8g screens (decision 127) | `GameContent/UI/States/` | 7 | 1,127 + 830 = 1,957 (8g2j 435, 8g3i 323, 8g4b3 `UIGamepadHelper` 369, 8g4f 138, 8g6d 336, 8g7f 329, 8g8h 27) |
| `ItemSlot` gamepad functions | `UI/ItemSlot.cs` | 1 | 813: `GetGamepadPointForSlot` 2989-3119, `GetGamepadInstructions` and the quick-craft and craft-slot texts 3965-4646 |
| `Main` input paths | `Main.cs` | 1 | 388 in scope: chat toggle and handle 18463-18571, `DoUpdate_HandleInput` and the hotkeys 18572-18716, `UpdateViewZoomKeys` 16986-16997, the char listener 10769-10777, `GetInputText` and `PasteTextIn` 20212-20324 |
| `Player` input consumers in scope | `Player.cs` | 1 | 310: `SelectionRadial` 553-746, `HandleHotbarControls` 32072-32102, the hotbar interrupt 24352-24436 |
| Reforge panel (a sender gap) | `Main.cs` | 1 | 128: 42446-42573 |
| Preferences (JSON store of both files) | `IO/Preferences.cs` | 1 | 235 |
| Uses of the input layer by the UI | all | — | `PlayerInput.` 223 uses in `Main.cs`, 137 in `ItemSlot.cs`, 116 in `UIManageControls.cs`, 114 in `Player.cs`, 95 in `UILinksInitializer.cs`; `UILinkPointNavigator.SetPosition` 105 call sites (41 in `Main.cs`), `Shortcuts.` 184 |

In scope: about 12,585 C# lines (the sum of the table below). Not ported: `PlayerInput.cs` 553-637 (`AddInputSnapshotComponents`, vanilla's own
test hook: its list of fields is the dump list of the probe, see "Tooling"), 19 lines of header, `UIVirtualKeyboard` (1,082,
dropped), the Workshop, resource pack and report screens' link points (hidden screens).

What the Rust side has today (checked by reading the code):
- `trs_platform/src/lib.rs` (227 lines): `Event::Key { scancode (SDL scancode value = USB HID usage), pressed, repeat }`,
  `MouseMove`, `MouseButton` (5 buttons), `MouseWheel { dx, dy }` (SDL float notches), focus, resize. No text input event,
  no clipboard, no gamepad, no cursor hide or warp, no key repeat control. `sdl3` crate 0.20.0 (in `Cargo.lock`) has, from
  reading its source: `keyboard::TextInputUtil` (start, stop, set_rect), `clipboard`, `gamepad` (with `set_rumble`),
  `joystick` (attach of a virtual joystick) and `event::push_event`. Not tried.
- `trs_client/src/main.rs` (579 lines) uses only Esc, the arrow keys, `=`, `-` and the wheel, for the world viewer. No
  input loop, no `trs_ui` call, no sim loop (`tools/PLAYTEST_8.md`).
- The sim's input (`terraria_rs/src/sim/input.rs`): `PlayerInput { tick, player, source, controls (IN_*, all 32 bits
  used), requests (REQ_*; bits 0-16 used, 17-31 free), direction, pulley_dir, grav_dir, selected_item, mouse_world_x/y,
  light_bits (LB_*, all 8 used), cube_proj, wing_light }`, and the local player's channel `PlayerLocalInput`
  (`player.rs` 1900-1913: `controls`, `requests`, `light_bits`, up to **4** command records of 16 bytes, 80 bytes).
  Today the producer of these words is the managed host (`SimInput.Capture` from `Player` fields). The native client has
  no producer.
- `trs_ui`: `DrawInput { mouse, left, trigger_left, ignore_mouse_interface, using_gamepad, text }` (`draw.rs` 86), mouse
  events on elements (`input.rs`), text as caller strings, `RadialInput` and `BannerInput` with gamepad flags, the
  controls screen with `ControlsOut::{Back, SwitchProfile, BeginRebind, ResetToDefaults, ToggleOption, Slider}`, the
  command list `ui_commands.rs` (kinds 0-22), `ControlsBindings` (`controls_screen.rs`: per input mode, per bind name,
  the key list), and `SetSnapPoint` kept as data.
- Vanilla's own record and replay: `csharp/client/PortDiag/Oracle.cs` 392-470 (`Oracle.Input`, called right after
  `PlayerInput.UpdateInput` in `Main.DoUpdate_HandleInput`, 18574-18576): `ORACLE_INPUT_RECORD` writes a line per tick
  (`INPUT tick u d l r j t g ml mr mx my`), `ORACLE_INPUT_REPLAY` overwrites those 9 triggers and the mouse. It sits AFTER the raw
  read, so it cannot test the raw-to-trigger path. `csharp/spike/headless/UiLayoutProbe.cs` with `ui_event_script.tsv`
  is the pattern for a headless vanilla probe with a scripted event file; `tools/build-lang-probe.sh` for a small probe.
- The user's real `~/.local/share/Terraria/input profiles.json` exists (25,989 bytes, LF line endings): five profiles
  ("Redigit's Pick", "Yoraiz0r's Pick", "Console (Playstation)", "Console (Xbox)", "Custom"), each with `Last Launched
  Version`, `Settings` (15 keys), `Mouse And Keyboard`, `Gamepad`, `Mouse And Keyboard UI`, `Gamepad UI`; bindings are XNA
  `Keys` names (`W`, `Space`, `Escape`, `LeftShift`, `Mouse1`) and `Buttons` names (`LeftThumbstickUp`, `LeftTrigger`, `Y`). Read-only
  reference; every run below uses a copy.
- On Linux vanilla's `PrettyPrintProfiles` (`PlayerInput.cs` 2039-2058) splits on `\r\n`, which never occurs there, so the
  file is plain Newtonsoft indented JSON (2 spaces, one array element per line, as the real file shows). The Windows
  pretty print is not needed for the native port (Decision D13).
- Vanilla has no rumble (`grep SetVibration` over `pristine/` finds nothing), no touch code, and no gamepad code outside
  the files above.

## Boundary with step 10 (live feeds)

Step 9 owns everything from the device to the places the rest of the port reads:
- raw events to `PlayerInput` state, trigger sets, input mode, cursor mode (a to b below);
- the input words and commands the sim takes (`PlayerLocalInput`: `controls`, `requests`, `selected_item`, `mouse_world`,
  `light_bits`, command records) built from that state, as a pure function, and the `TRS_INPUT=1` harness;
- the caller inputs of the already built UI parts that are input values (`DrawInput`, mouse, text, `RadialInput` and
  `BannerInput` gamepad flags, `IgnoreMouseInterface`, `controlTorch`, `blockMouse`, cursor modes, the link point
  positions) as feed functions in `trs_client/src/input_feed.rs`;
- the senders of command kinds 8-22 (and the live drivers of 2-7) as pure functions plus a per-tick collector;
- rebinding, profiles, `input profiles.json`, text editing, the window hotkeys, the gamepad UI navigator.

Step 10 (a and b) owns, as the plan 70 handoff and `## 8i what the full gate owes` (item 5) say: the layer driver (calling the 43
layers each frame), the client's sim tick loop that hands `PlayerLocalInput` to the sim and reads the snapshot back, the
snapshot to UI feeds (inventory rows, hover rows, container rows, map), the effect queue to sound, the `SceneMetrics`
feeds, the house banners' state source (10b), `set_item_count`, the managed host's player and world lists, and chat send
and NPC choices (net layer, step 13). Where a step 9 function needs a value that only step 10 can read, the function takes
it as a caller input and a test supplies it. No sub-step below runs the world in the native client.

## Sub-steps

Each stop is a few hundred to about 1.5k lines of Rust. "C#" is the vanilla lines in scope (`wc -l` ranges, from
`pristine/Terraria/`; all ranges are in the named file). "Rust" is an estimate; "gen" is generated code from a script
(counted in the total, not hand-written). "Decision" says what the sub-step waits for: **none** (build first), **default**
(built with the bracketed default of a decision in the batch; changing the answer later is a small edit), **waits**
(not built before the user answers).

New crate for the pure ports: `rust/crates/trs_input` (no SDL, no I/O except the two settings files; Decision D12). SDL stays
in `trs_platform`; the feeds and senders live in `trs_client`.

### 9a. The `GameInput` port (pure Rust, `trs_input`)

| | Scope (C# ranges) | C# | Rust (est.) | Check | Decision | After |
|---|---|---|---|---|---|---|
| 9a0 | **Tooling first** (no vanilla change): the raw-input probe and its script format, the FNA behaviour probe, the compare script (see "Tooling the checks need", T1 and T2) | 0 | 200 Rust replay harness (+ about 1,000 C#, Python, shell) | the probe runs vanilla over a 10-tick script and writes a dump; the Rust harness reads the same script | none | — |
| 9a1 | **Data model:** `InputMode` 1-10, `CursorMode` 1-7, `PresetProfiles` 1-10, `TriggerNames` 1-124, `TriggersSet` 1-781 (60 trigger properties, `Reset`, `CloneFrom`, `SetupKeys`, `GetNavigatorDirections`), `TriggersPack` 1-43, `KeyConfiguration` 1-94 (`Processkey`, `CopyKeyState`, `ReadPreferences`, `WritePreferences`, `DoGrappleAndInteractShareTheSameKey`), `PlayerInput` 229-237 (`KnownTriggers`). `TriggersSet` properties and `TriggerNames` are generated by `tools/gen-input-triggers.py` from the pristine source | 1,078 | 600 (300 gen) | tests re-derive the trigger list, the order and the names from `pristine/` (the 8i1 pattern, skipped when the source is absent); `Processkey` and `CopyKeyState` truth tables; `TriggersPack.Update`/`CompareDiffs` (JustPressed/JustReleased) over a scripted sequence. Then T1 run: the same scripted triggers in the probe | none | — |
| 9a2 | **XNA tables:** `Keys` (names and values), `Buttons` (names and the exclusion mask `2145386496`, `PlayerInput.cs` 1047), `ButtonState`, the SDL scancode to `Keys` and SDL keycode to `Keys` maps, the SDL gamepad button to `Buttons` map. Names and values generated from the game install's `FNA.dll` by reflection (`tools/gen-input-tables.sh`, runs the probe project), committed (they are an API and file-format fact: the names are in the user's saved profiles) | 0 | 800 (400 gen) | every `Keys` and `Buttons` name round trips; T2 (the FNA probe) gives the expected `Keys` for each synthetic SDL key and the table equals it for the layouts it can set (US, plus the keycode and scancode modes) | default (D2) | 9a0 |
| 9a3 | **Profiles, presets, file:** `PlayerInputProfile` 1-367 (load, save, `ConditionalAdd`, the copy functions, `UsingDpadHotbar`, `UsingDpadMovekeys`), `PlayerInput` 716-871 (`SetSelectedProfile`, `Initialize` with the five profiles and four originals, `Save`, `Load`, `ManageVersion_1_3`, `LockGamepadButtons`), 2039-2068 (pretty print, kept as a documented no-op on LF), `Reset` 2069-2524 (the four presets, generated by `tools/gen-input-presets.py` from the pristine source into a table), `IO/Preferences.cs` 1-235 as a small JSON reader and writer (hand-written, as `trs_client/audio.rs` already does for `config.json`; no new dependency, D12) | 1,244 | 1,100 (450 gen) | (a) the generated presets equal a dump of vanilla's `PlayerInput.Profiles` after `Initialize` (T4 probe); (b) on a COPY of the real file: load then save equals vanilla's own load then save of the same copy, byte for byte (T4); (c) the user's file loads with every key kept | default (D13: shared file path) | 9a1, 9a2 |
| 9a4 | **Input state, keyboard, mouse, modes:** `PlayerInput` 20-214 (`SettingsForUI` with the cursor mode rules, `FastUseItemMemory`), 215-228 and 238-552 (the statics, `CurrentInputMode` with `OnBindingChange`, `UsingGamepad`, `IgnoreMouseInterface`, `InvisibleGamepadInMenus`, `ListenFor`, `ResetInputsOnActiveStateChange`, `GetPressedKeys`), 638-715 (building mode), 872-975 (`UpdateInput`, `UpdateMainMouse`, the zoom caches, `UpdateHousingCursor`), 1395-1545 (`MouseInput`, `KeyboardInput` with `blockKey` and the Alt+Tab rule), 1694-1717 (`PostInput`), 2015-2038 (cache and uncache positions), 2525-2576 (`SetZoom_*`). Takes raw `KeyboardState`, `MouseState` and the focus flags as structs (`RawInput`), and the game values it reads (`Main.gameMenu`, `playerInventory`, talk NPC, sign, chest, `ingameOptionsWindow`) as a caller struct | 957 | 900 | T1 over three scripts: keyboard-only (movement, hotbar keys, a held key across a focus loss), mouse (buttons 1-5, wheel, position with `RawMouseScale`), mixed with a cursor mode switch; the dump compares `Triggers.Current/Old/JustPressed/JustReleased` for the 60 names, `CurrentInputMode`, `MouseX/Y`, `ScrollWheelDelta`, `WritingText`, `CurrentCursorMode`, `FramesSinceLastTimeInMouseMode`, `HotbarScrollCD`, `HotbarHoldTime` | none | 9a1, 9a3 |
| 9a5 | **Gamepad input path:** `PlayerInput` 976-1394 (`GamePadInput`: first connected of four, input mode choice UI versus gameplay, the button loop and its lock, thumbstick directions, deadzones, scroll from the right stick, triggers, cursor movement from the right stick, `SmartSelect` pointer use), 1718-1784 (`HandleDpadSnap`). Takes a `GamepadState` struct (buttons, two sticks, two triggers, connected) | 486 | 450 | T1 over two scripts: a stick sweep through every deadzone edge (profile values), button presses and locks, a UI-mode and a gameplay-mode run with a mode switch; dump as 9a4 plus `GamepadThumbstickLeft/Right`, `_buttonsLocked`, `DpadSnapCooldown` | none | 9a4 |
| 9a6 | **Instruction text and glyph tags:** `PlayerInput` 1785-2014 (`ComposeInstructionsForGamepad`, `GrappleInstructionOccupied`, `BuildCommand`, `GenerateInputTag_ForCurrentGamemode`, `LocalizeKey`, `GenerateGlyphList`, `GenerateRawInputList`). Feeds `DrawGamepadInstructions` (8e1k), the keybinding items' glyph text and the link point page strings | 230 | 220 | the strings for the 15 gamepad hint states equal a vanilla dump (T1 extension: print `ComposeInstructionsForGamepad` per scripted state); `BuildCommand` over the profile bindings | none | 9a3, 9a5 |
| 9a7 | **Lock-on and the smart select pointer:** `LockOnHelper` 1-538 (modes, target search, `Update`, `HandlePressing`, `CycleUseModes`, the lock position writes to the mouse, `Draw` 413-494: the layer 5 plate and the lock-on cursor), `SmartSelectGamepadPointer` 1-68. Reads NPC rows and `Collision.CanHit` / `CanHitLine` (already in Rust: `tile_grid.rs`) through a caller struct | 606 | 560 | target choice per mode over 3 NPC layouts and 3 player positions compared with a vanilla dump (T1 extension: `LockOnHelper.AimedTarget`, `_canLockOn`, the mouse override); the draw records of `Draw` equal the 8a recorder's | none | 9a4, 9a5 |
| 9a8 | **Hotbar selection and the radials' triggers:** `Player.cs` 553-746 (`SelectionRadial`: the dpad4, circular and quick modes, bindings, `Update`), 32072-32102 (`HandleHotbarControls`), 24352-24436 (the hotbar keys that interrupt item use); the wheel step `ScrollWheelDelta / -120`. Output: `selected_item` for `PlayerInput`, and the `RadialInput` values of the built layer 34 (`radial_hotbars.rs`, 8i follow-up) | 310 | 300 | per tick `selectedItem` over a script of keys 1-0, plus/minus, wheel steps with the radial hold time, and the radial opacity inputs, equal to vanilla's dump (T1 extension) | none | 9a4, 9a5 |

### 9b. The SDL3 glue (`trs_platform`; no SDL type leaves it)

| | Scope | C# | Rust (est.) | Check | Decision | After |
|---|---|---|---|---|---|---|
| 9b1 | **Keyboard, mouse, text, clipboard, focus:** extend `Event` with `Text { utf8 }`, `KeyDown` carrying scancode and keycode, `Clipboard get/set`, `start_text_input`/`stop_text_input` (called only while a text box has focus, `WritingText`), mouse wheel as 120-unit integers with the fractional remainder kept (XNA's `ScrollWheelValue` is cumulative, 120 per notch), mouse position in the units `RawMouseScale` expects, OS cursor hidden (vanilla draws its own), focus loss releasing all keys and buttons, `RawInput` filled once per tick from the latest state. Mapping with the 9a2 tables | 0 (FNA reference) | 450 | on the SDL dummy video driver, synthetic events (`push_event`) for every key class, the wheel (integer and fractional), text with a multi-byte character, a held key across focus loss; the resulting `RawInput` equals T2's expectations (FNA fed the same SDL events) | default (D2 layout, D4 text) | 9a2, 9a4 |
| 9b2 | **Text editing and the window hotkeys:** `Main.cs` `GetInputText` 20212-20319 and `PasteTextIn` 20320-20324 (backspace repeat, Ctrl+Z/X/C/V, Shift+Delete/Insert, `inputTextEnter`, `inputTextEscape`, the char listener 10769-10777), `DoUpdate_Enter_ToggleChat` 18463-18497, `DoUpdate_HandleChat` 18498-18571 (key part only; the send is the net layer's, step 13), `DoUpdate_HandleInput` 18572-18586, `DoUpdate_AltEnter_ToggleFullscreen` 18587-18603, `DoUpdate_F11_ToggleUI` 18604-18627 (decision 19), `DoUpdate_F10_ToggleFPS` 18694-18716, `UpdateViewZoomKeys` 16986-16997. The text editing is the one the 8e2j chat input state machine and the text boxes take as a caller string | 388 | 380 | `GetInputText` over a script of 40 key and char events (typing, repeat, paste, undo, clear, a multi-byte char) equals vanilla's output string per call (probe T1 extension; clipboard stubbed in both); hotkeys: the toggles and their release rules over a script | default (D15: F7, F8, F9 are developer diagnostics, not ported) | 9a4, 9b1 |
| 9b3 | **Gamepad glue:** SDL3 gamepad API to the `GamepadState` of 9a5: the 15 buttons and two sticks and two triggers as XNA gives them (FNA's thumbstick dead zones and the trigger threshold, measured by T2, applied before the profile's), hot-plug by events with vanilla's "first connected of four" rule, open and close of devices, `Main.SettingBlockGamepadsEntirely` and `AllowUnfocusedInputOnGamepad` rules (the focus rules of 8h8a `FocusHelper` exist). No rumble (vanilla has none) | 0 | 420 | SDL3 virtual joystick (attached in the test) driven through a script of axes and buttons: the `GamepadState` equals T2's expectation (FNA fed a virtual joystick) for the same inputs; plug and unplug order test | default (D5 rumble none, D8 hot-plug) | 9a5 |

### 9c. Gamepad UI navigation (`trs_input` for the model, `trs_ui` and `trs_client` for the pages)

Order inside this family: the model first (all decision-free), then the pages by screen group. Pages 9c4-9c8: D1 (a) approved, staged last; the user can stop after any of them.

| | Scope (C# ranges) | C# | Rust (est.) | Check | Decision | After |
|---|---|---|---|---|---|---|
| 9c1 | **Navigator core:** all of `UI/Gamepad/`: `UILinkPoint` 1-57, `UILinkPage` 1-169, `UILinkPointNavigator` 1-596 (`Shortcuts` statics, `Update`, `GoToDefaultPage`, `ChangePage`, `ChangePoint`, `SuggestUsage`, `SwapToSuggestion`, `ForceMovementCooldown`, `DrawLinks` for the debug lines), `GamepadPageID` 1-68, `GamepadPointID` 1-510 (constants: generated by `tools/gen-gamepad-ids.py`), `GamepadMainMenuHandler` 1-107 (menu modes 17 and 2 handler) | 1,507 | 1,370 (520 gen) | T3 (`UiLinkProbe`, new): with a hand-built page set, scripted directions give the same point sequence, cooldowns and page swaps as vanilla; ids table equals pristine | none | 9a5 |
| 9c2 | **Initializer helpers:** `UILinksInitializer` 1-107 (`SomeVarsForUILinkers`, the focus properties, `HandleSliderHorizontalInput`/`Vertical`: the ids 1000-1008 sliders' gamepad `Func`), 2072-2578 (`MoveToArmorIfHighlighted`, `MoveToEquipIfHighlighted`, `MoveToDisplayDollIfHighlighted`, `MoveToHatRackIfHighlighted`, `TryQuickCrafting` (a sender: kind 11 through `CraftingRequests.CraftItem`), `CanEnterCreativeMenu`, the corner-wrap page ids, `OnFancyUIPageMoveAttempt`, `FancyExit`, `FancyUISpecialInstructions`, `HandleOptionsSpecials`) | 614 | 560 | helper outputs over 12 fixture states (mouse item over each slot class, recipe selected, fancy UI pages); slider helper table over 20 stick values | none | 9c1 |
| 9c3 | **`ItemSlot` gamepad functions:** `ItemSlot.cs` 2989-3119 (`GetGamepadPointForSlot`, all contexts), 3965-4646 (`GetGamepadInstructions` for every context, `GetQuickCraftGamepadInstructions`, `GetCraftSlotGamepadInstructions`). The slot draw (8d1) already reads `flag2` (the highlight) from the navigator's current point: this gives it the point id | 813 | 750 | `GetGamepadPointForSlot` for every context and 60 slot numbers equals a vanilla dump; the instruction strings per context and item class (30 fixtures) | none | 9a6, 9c1 |
| 9c4 | **Pages, in-game inventory group** (pages 0 inventory, 1 coins, 2 ammo, 3 armor, 7 equipment, 8 tabs, 16 PVP, 17 info accessories, 18 builder accessories, 19 buffs, 20 display doll, 21 hat rack): `UILinksInitializer` 199-397, 398-438, 439-478, 479-659, 746-792, 794-834, 990-1077, 1078-1157, 1561-1679, 1680-1733, 1734-1780, 1965-2003. Plus the producer sites in the ported draws: the 8c/8d draws call `UILinkPointNavigator.SetPosition` where `Main.cs` and `ItemSlot.cs` do (about 50 of the 105 sites: `Main.cs` 41, `ItemSlot.cs` 9) and set the `Shortcuts` values they set. Each producer is an out value `LinkPointOut { id, position }` of the draw, empty with no gamepad | 976 | 900 | T3 with fixture states: the initial `LinkMap` of every page (ids, enabled, four neighbours, `PageOnLeft`/`PageOnRight`) equals a vanilla dump, then the `UpdateEvent` rewrites (state-dependent neighbours) per fixture; the producers' positions equal the dump at three UI scales | D1 (a), D9 (a): approved | 9c2, 9c3 |
| 9c5 | **Pages, containers, crafting, shops and the dialogs of the world:** pages 4 chest (660-744), 13 NPC shop (836-873), 5 reforge (875-905), 6 NPC housing and banners (906-989), 9 craft small (1158-1307), 10 craft big (1308-1386), 11 and 12 hair (1387-1469), 14 and 15 cloth (1781-1897), 22 and 23 banner claiming (2004-2066), 24 new crafting (1954-1964). Producer sites: `ChestUI.cs` 7, `CraftingUI.cs` 17, `BannerClaimingUI.cs` 13, `NewCraftingUI.cs` 3 and the `Main.cs` shop and reforge sites | 741 | 700 | as 9c4, fixtures: chest open, shop open, crafting with 40 recipes, hair window | D1 (a), D9 (a): approved | 9c4 |
| 9c6 | **Pages, menus and dialogs:** page 1000 main menu (108-135), 1003 NPC chat (136-198), 1001 and 1002 in-game options (1470-1560), 1004 fancy UI (1898-1922), 1005 creative menu (1923-1953); the gamepad lines of menu modes 17 and 2 (8g1 statuses), `IngameOptions.cs` (19 sites), `NPCChatPanel.cs` (3), 8e3 points 2800-2813, 2600-2605, 3000, and the creative snap points (`UICreativePowersMenu` 7, `UICreativeInfiniteItemsDisplay` 4) | 238 | 260 | as 9c4 for each page | D1 (a), D9 (a): approved | 9c1 |
| 9c7 | **Screen blocks, character and world screens (parts 8g2j, 8g3i, 8g4b3):** `UIGamepadHelper.cs` 1-369 (link strips and grids, `RemovePointsOutOfView`, `MoveToVisuallyClosestPoint`), `UICharacterCreation` 2029-2370 (with `SetPitchSlider_GamePad`, `UpdateHSL_*`), `UICharacterSelect` 219-311, `UIWorldSelect` 254-349, `UIWorldCreation` 1195-1378, `UIWorldCreationAdvanced` 507-535, `UIWorldCreationAdvancedSecretSeedsList` 449-462, `UIWorldLoad` squiggle (3000) | 1,127 | 990 | link order equal for the fixture of each screen (the 8g scope's check): T3 dumps the screen's points after its `Recalculate` | D1 (a): approved | 9c1, 9c2 |
| 9c8 | **Screen blocks, controls, bestiary, emotes, achievements (parts 8g4f, 8g6d, 8g7f, 8g8h):** `UIManageControls` 961-1098 (ids 1000-1008 for the sliders, `ForceMoveTo`, the rebinding lock), `UIBestiaryTest` 525-860 (`TryMovingPages` 856), `UIEmotesMenu` 330-658, `UIAchievementsMenu` 197-223 | 830 | 770 | as 9c7 | D1 (a): approved | 9c7 |

### 9d. Rebinding and key capture (the 8g4 controls screen)

| | Scope | C# | Rust (est.) | Check | Decision | After |
|---|---|---|---|---|---|---|
| 9d1 | **Capture and profile edits:** `PlayerInput.cs` 1546-1693 (`DebugKeys`, `FixDerpedRebinds`, `FixKeysConflict`, `ResetKeyBinding`, `CheckRebindingProcessGamepad`, `CheckRebindingProcessKeyboard`) plus the glue that turns the screen's out events into profile writes: `ControlsOut::BeginRebind { bind_name, input_mode }` to `ListenFor` (9a4) and the capture state (the next key or button becomes the binding, Escape and the conflict rule as vanilla), `ResetToDefaults { group, source_profile, input_mode }` to `CopyGameplaySettingsFrom` and its siblings (9a3), `SwitchProfile`, `ToggleOption(DpadLayout, ThumbstickInvert, DashControl, PanControl, GlyphStyle)`, `Slider(SliderChange { Deadzone, HotbarRadialHoldTime, InventoryMoveCd })` to the profile fields and a save of `input profiles.json`; the `ControlsValues` (including `ControlsBindings`, `ListeningTrigger`) refreshed back to the screen each frame. The capture pages (modes 27, 272727) stay removed (8g decisions) | 148 | 420 | a scripted rebinding session in T1 (listen, press, conflict, reset, profile switch, a deadzone slider) gives the same profile dump and the same saved file (copy) as vanilla; the `ControlsValues` of the screen equal the dump | none | 9a3, 9a4, 9a5 |

### 9e. The senders (command kinds 2-22)

Pure functions in `trs_client/src/senders.rs` (new) and a per-tick collector: they take the UI out events and the sender facts,
and write up to four `PlayerLocalCommand` records (`PLAYER_LOCAL_COMMAND_SLOTS`) into `PlayerLocalInput`. Kinds 2-7 have
record builders in `item_inputs.rs`; kinds 8-22 are table-driven from `ui_commands.rs`. No input bit, snapshot field or ABI
change in 9e1 or 9e3.

| | Scope | C# | Rust (est.) | Check | Decision | After |
|---|---|---|---|---|---|---|
| 9e1 | **Kinds 2-10, live drivers:** slot clicks 2-7 (hover to the click router to the builders), 8 CHEST_BUTTON (`ChestPanelOut.clicked_button`), 9 INV_SORT (`InventorySortOut`, flag: pending inventory actions), 10 SHOP_BUY (`ShopPanelOut.buy`: shop slot, button, facts word of `stackSplit`, `superFastStack`, `cursorOverride == 2`); the click router from mouse events to `UserInterface` events and `ItemSlot` clicks; the client-kept clocks the facts read | 0 | 700 | each kind: out event in, record out, equal to the 8d battery's fixtures for the same click (`item_inputs.rs` tests extended); the four-record limit and its overflow rule tested | none | 9a4 |
| 9e2 | **Kinds 11-12, CRAFT and REFORGE:** add the craft click as a field of `CraftingPanelOut` (60 lines in `crafting.rs`: today the click is not an out event), sender for kind 11 (recipe index, button, `CraftWord`); port the reforge panel `Main.cs` 42446-42573 (draw, price, the click) as `reforge_panel.rs` and its out event, sender for kind 12 (price low and high words, `ReforgeWord`); both from the 9c2 gamepad route too (`TryQuickCrafting`) | 128 | 450 | craft: the record for 20 recipes and both buttons equals the 8d6 fixtures; reforge: draw records equal the 8a recorder's if a scene exists (none today: a scene is NEW, 8a recorder), else fixture tests only | none: op 14 approved (plan 70 decision 90) and kind 12 confirmed (decision 92), reconfirmed 2026-12-17 (D16) | 9e1 |
| 9e3 | **Kinds 13-22:** 13 RESPAWN_SKIP (`YouDiedOut.skip_respawn_requested`, facts: `AllowsRespawnTimerSkip`, the jump edge), 14 and 15 (`NpcClick::Talk`, `ElderSlimeFree`: NPC slot, `TalkWord`/`FreeWord`), 16 and 17 (`HairEvent`: style, colour, stylist, availability and price are sender bits, decision 114), 18 (`DresserEvent`), 19 (`PylonOut.click`: index into the v58 list, the `listed` bit), 20 (`EmoteMenuOut::PickEmote`: the 27 unlock bits are sender facts), 21 (`CreativeMenuOut::SetPower` plus a slider-drag producer: one record per drag change, f32 bits in `ints[1]`), 22 (`SacrificeOut::Request`: add the slot's stack to the request, a `trs_ui` change with no snapshot field: `creative_sacrifice.rs` keeps the slot, so the sender reads it there). Kinds 16-22 decline in multiplayer until step 13 (decisions 113, 129): the sender still sends | 0 | 650 | per kind: out event in, record out, equal to the `ints` layout in `player.rs` 1807-1884 (the wire format tests of 8e1-8g exist: each kind's word packers are reused, not rewritten) | none | 9e1 |

### 9f. The client session and the close-out

| | Scope | C# | Rust (est.) | Check | Decision | After |
|---|---|---|---|---|---|---|
| 9f1 | **Triggers to the sim, feeds and the `TRS_INPUT=1` harness:** `TriggersSet.cs` 782-945 (`CopyInto`, `CopyIntoDuringChat`, `ShouldLockTileUsage`) as `controls_from_triggers`: `IN_UP` .. `IN_MAP_STYLE`, `IN_USE_ITEM` (MouseLeft gated by `blockMouse` and `mouseInterface`), `IN_USE_TILE`, `IN_INV`, `REQ_QUICK_BUFF`, `REQ_LOADOUT_*` edges, `REQ_USING_GAMEPAD`, `REQ_SMART_CURSOR_IS_USED`, `REQ_SHIFT_HELD`, `REQ_CONTROL_HELD`, `IN_GAMEPAD_IDLE`, `selected_item` (9a8), `mouse_world` (screen to world through the zoom), `light_bits` options; `input_feed.rs` (`DrawInput`, `RadialInput`, `BannerInput` flags, text, cursor modes, link point positions); `TRS_INPUT=1` (events through 9b and 9a, the dump line per tick to stdout, optional record of the raw script) | 164 | 600 | for each tick of the T1 scripts, the words equal `SimInput.Capture` of the managed host over the same raw script (existing code, run by the probe build); the feeds equal the caller structs a vanilla dump would fill | D10 approved: `requests` bits 17 `REQ_MOUSE_INTERFACE` and 18 `REQ_BLOCK_MOUSE` | 9a4, 9a5, 9a8, 9b1, 9e1 |
| 9f2 | **Close-out:** mod hooks (trigger registry, key configuration per name, link page registry), `tools/PLAYTEST_9.md`, the parity checklist, the status of every sub-step, `VALIDATION_RULES.md` rows to add (the parent edits), the Handoff to 10 | 0 | 300 | registry tests (a mod adds a trigger, a binding and a page without touching vanilla ones); the checklist complete | none | last |

### Totals and order

| Family | Sub-steps | C# in scope | Rust (est.) |
|---|---|---|---|
| 9a `GameInput` port | 9 (9a0-9a8) | 4,911 | 5,130 (of which about 1,200 gen) |
| 9b SDL glue | 3 | 388 | 1,250 |
| 9c gamepad UI navigation | 8 | 6,846 | 6,300 (of which about 520 gen) |
| 9d rebinding | 1 | 148 | 420 |
| 9e senders | 3 | 128 | 1,800 |
| 9f session and close-out | 2 | 164 | 900 |
| Total | 26 stops (35 sub-steps after the splits below) | 12,585 | about 15,800 Rust, plus about 1,000 lines of probe C#, Python and shell |

Note on the C# total: each file range is counted once; `PlayerInput.cs` contributes 2,472 of its 2,576 lines (553-637 and the header are out), `TriggersSet.cs` 945, and the 9c rows cover `UI/Gamepad/` (1,507), `UILinksInitializer` (2,569 of 2,578), the 8g gamepad blocks (1,957) and `ItemSlot` gamepad (813).
About 12.6k C# lines for about 15.8k Rust (1.25 Rust per C# line: the generated tables, the glue and the senders have no C# source; the gamepad pages are about 1:1).

**Dependency order** (arrows are "after"):
1. 9a0 (tooling) then 9a1, 9a2 (parallel in principle, one stop each).
2. 9a3, 9a4, 9a5, 9a6, 9a7, 9a8 in that order (9a3 and 9a4 need 9a1 and 9a2; 9a6 needs 9a3 and 9a5; 9a7 and 9a8 need 9a4 and 9a5).
3. 9c1, 9c2, 9c3 (decision-free, can run any time after 9a5; they give the pages their model).
4. 9b1, 9b2, 9b3 (SDL glue; 9b1 needs 9a2 and 9a4, 9b2 needs 9b1, 9b3 needs 9a5).
5. 9d1 (rebinding), 9e1, 9e3, then 9e2.
6. 9f1 (the session), which makes keyboard and mouse complete as an input layer.
7. 9c4 to 9c8 (the gamepad pages), staged: the user can stop after any of them.
8. 9f2 close-out.

**All decisions answered (2026-12-17):** every stop can be built in the dependency order; none waits for the user.
The stop list to build is the split list in "Sub-step splits" (35 sub-steps). Each sub-step still ends with its status
section and a local commit, and the next one starts on the user's go (or as the user directs for a run of them).

## Sub-step splits (user, 2026-12-17: "make sub steps for each step when the work is big")

Rule used: a stop is split when it is above about 800 C# lines in scope or about 700 Rust lines (hand-written plus
generated), or when it mixes two kinds of work (tooling and port, model and producer sites). Split points are method
boundaries read from `pristine/Terraria/` on 2026-12-17 (`grep -n` of the method headers). The checks of the parent stop are
divided with the code; a stop not listed here is built as one sub-step, as its row above says. The Rust estimates split
the parent's estimate in proportion to the C# lines (the generated part stays with the generator).

| Parent | Sub-step | Scope (C# ranges; file as in the parent row) | C# | Rust (est.) | Check (from the parent) |
|---|---|---|---|---|---|
| 9a0 (tooling, ~1,000 + 200) | **9a0a** | T1 only: the rewriter mode `input-raw` (the three XNA reads in `PlayerInput` and the one in `Main.GetInputText` routed to a scripted source), `csharp/spike/headless/InputProbe.cs` and its build script, the `input_script.tsv` format, `tools/input-check.py`, the Rust replay harness in `trs_input` | 0 | 200 Rust + ~650 C#/Python/shell | the probe runs vanilla over a 10-tick script and writes the dump; the Rust harness reads the same script; the rewriter mode is idempotent (a second apply changes nothing) |
| | **9a0b** | T2 only: the FNA behaviour probe (synthetic SDL3 events (the game's FNA backend is SDL3), layout hint, wheel steps, a virtual joystick) and its table output; plus the FNA source read (reference only) recorded next to the measured values | 0 | 0 Rust + ~350 C#/shell | T2 prints the `SDL key to Keys` table, the dead zones, the wheel units and the key repeat; each value states whether the source read agrees |
| 9a3 (1,244 C#, 1,100 Rust) | **9a3a** | `IO/Preferences.cs` 1-235 (JSON reader and writer, hand-written, D12) and `PlayerInputProfile.cs` 1-367 (load, save, `ConditionalAdd`, the copy functions, `UsingDpadHotbar`, `UsingDpadMovekeys`) | 602 | 520 | the reader and writer round-trip a COPY of the user's `input profiles.json` with every key kept; `PlayerInputProfile` load then save of one profile equals the input |
| | **9a3b** | `PlayerInput.cs` 716-871 (`SetSelectedProfile`, `Initialize`, `Hook_OnEnterWorld`, `Save`, `Load`, `ManageVersion_1_3`, `LockGamepadButtons`, `IsGamepadButtonLockedFromUse`), 2039-2068 (the pretty print, a documented no-op on LF), `Reset` 2069-2524 through `tools/gen-input-presets.py`; the T4 probe (`InputProfileProbe`) | 642 | 580 (450 gen) | (a) the generated presets equal T4's dump of `Profiles` and `OriginalProfiles` after `Initialize`; (b) on a COPY: load then save equals vanilla's own load then save byte for byte |
| 9a4 (957 C#, 900 Rust) | **9a4a** | `PlayerInput.cs` 20-214 (`SettingsForUI` and the cursor mode rules, `FastUseItemMemory`), 215-228 and 238-552 (the statics, `CurrentInputMode` and `OnBindingChange`, `UsingGamepad`, `IgnoreMouseInterface`, `ListenFor`, `InvalidateKeyboardSwap`, `ResetInputsOnActiveStateChange`, `GetPressedKeys`), 638-715 (fast use and building mode) | 602 | 560 | unit tests of the mode rules and the cursor modes; T1 script 3 (mixed, cursor mode switch) for the mode fields |
| | **9a4b** | `PlayerInput.cs` 872-975 (`UpdateInput`, `UpdateMainMouse`, the zoom caches, `UpdateHousingCursor`), 1395-1545 (`MouseInput`, `KeyboardInput` with `blockKey` and the Alt+Tab rule), 1694-1717 (`PostInput`), 2015-2038 (cache and uncache positions), 2525-2576 (`SetZoom_*`); `RawInput` and the caller struct | 355 | 340 | T1 scripts 1 and 2 (keyboard-only with a focus loss; mouse buttons 1-5, wheel, `RawMouseScale`): the 60 triggers in `Current/Old/JustPressed/JustReleased`, `MouseX/Y`, `ScrollWheelDelta`, `WritingText`, the counters |
| 9c1 (1,507 C#, 1,370 Rust) | **9c1a** | `GamepadPointID.cs` 1-510 and `GamepadPageID.cs` 1-68 through `tools/gen-gamepad-ids.py`; `UILinkPoint.cs` 1-57, `UILinkPage.cs` 1-169 | 804 | 640 (520 gen) | the id tables equal `pristine/` (the 8i1 pattern; `--check`); point and page unit tests |
| | **9c1b** | `UILinkPointNavigator.cs` 1-596 (`Shortcuts`, `SuggestUsage` .. `ClearSuggestion`, `GoToDefaultPage`, `Update`, `ResetFlagsEnd`, `GetInstructions`, `SwapToSuggestion`, `ForceMovementCooldown`, `SetPosition`/`GetPosition`, `RegisterPage`, `ChangePage`, `ChangePoint`, `ProcessChanges`, `DrawLinks`), `GamepadMainMenuHandler.cs` 1-107; the T3 probe (`UiLinkProbe`) | 703 | 730 | T3: with a hand-built page set, scripted directions give vanilla's point sequence, cooldowns and page swaps |
| 9c3 (813 C#, 750 Rust) | **9c3a** | `ItemSlot.cs` 2989-3119 (`GetGamepadPointForSlot`, all contexts), 3965-3982 (the two short `GetGamepadInstructions` overloads, `CanExecuteCommand`), 4507-4646 (`CanDoSimulatedClickAction`, `TryEnteringFastUseMode`, `TryEnteringBuildingMode`, `GetQuickCraftGamepadInstructions`, `GetCraftSlotGamepadInstructions`) | 289 | 270 | `GetGamepadPointForSlot` for every context and 60 slot numbers equals a vanilla dump; the quick-craft and craft-slot strings |
| | **9c3b** | `ItemSlot.cs` 3983-4506 (`GetGamepadInstructions(Item[], context, slot)`, every context) | 524 | 480 | the instruction strings per context and item class (30 fixtures) equal a vanilla dump |
| 9c4 (976 C#, 900 Rust) | **9c4a** | pages 0 inventory, 1 coins, 2 ammo, 3 armor: `UILinksInitializer.cs` 199-397, 398-438, 439-478, 479-659 | 461 | 400 | T3: the initial `LinkMap` of each page and the `UpdateEvent` rewrites per fixture state |
| | **9c4b** | pages 7 equipment, 8 tabs, 16 PVP, 17 info accessories, 18 builder accessories, 19 buffs, 20 display doll, 21 hat rack: 746-792, 794-834, 990-1077, 1078-1157, 1561-1679, 1680-1733, 1734-1780, 1965-2003 | 515 | 300 | as 9c4a |
| | **9c4c** | the producer sites of this group in the ported 8c/8d draws: `SetPosition` where `Main.cs` (41) and `ItemSlot.cs` (9) call it, and the `Shortcuts` values they set, as `LinkPointOut { id, position }` out values, empty with no gamepad | 0 (edits to ported Rust) | 200 | the producers' positions equal T3's dump at three UI scales; the existing `trs_ui` tests stay green with no gamepad |
| 9c7 (1,127 C#, 990 Rust) | **9c7a** | `UIGamepadHelper.cs` 1-369 (link strips and grids, `RemovePointsOutOfView`, `MoveToVisuallyClosestPoint`) and `UICharacterCreation.cs` 2029-2370 (`SetupGamepadPoints`, `MoveToVisuallyClosestPoint`, `TryMovingCategory`, `GetAndSet`, the sort and HSL helpers, with `SetPitchSlider_GamePad`, `UpdateHSL_*`) | 711 | 620 | T3: link order equal for the character creation fixture (each category tab) after its `Recalculate` |
| | **9c7b** | `UICharacterSelect` 219-311, `UIWorldSelect` 254-349, `UIWorldCreation` 1195-1378, `UIWorldCreationAdvanced` 507-535, `UIWorldCreationAdvancedSecretSeedsList` 449-462, the `UIWorldLoad` squiggle (3000) | 416 | 370 | T3: link order equal for each screen's fixture |
| 9c8 (830 C#, 770 Rust) | **9c8a** | `UIManageControls` 961-1098 (ids 1000-1008, `ForceMoveTo`, the rebinding lock) and `UIBestiaryTest` 525-860 (`TryMovingPages`) | 474 | 440 | as 9c7 for the controls and bestiary fixtures |
| | **9c8b** | `UIEmotesMenu` 330-658 and `UIAchievementsMenu` 197-223 | 356 | 330 | as 9c7 for the emote and achievement fixtures |

Not split (inside the limit): 9a1 (1,078 C# but mostly generated properties; 600 Rust, 300 gen), 9a2 (800 with 400 gen),
9a5, 9a6, 9a7, 9a8, 9b1-9b3, 9c2, 9c5 (741, 700), 9c6, 9d1, 9e1 (700), 9e2, 9e3, 9f1, 9f2.

**Sub-step list in build order (35):** 9a0a, 9a0b, 9a1, 9a2, 9a3a, 9a3b, 9a4a, 9a4b, 9a5, 9a6, 9a7, 9a8, 9c1a, 9c1b, 9c2,
9c3a, 9c3b, 9b1, 9b2, 9b3, 9d1, 9e1, 9e3, 9e2, 9f1, 9c4a, 9c4b, 9c4c, 9c5, 9c6, 9c7a, 9c7b, 9c8a, 9c8b, 9f2.
Keyboard and mouse are complete after 9f1 (25 sub-steps, about 11,900 Rust, including the gamepad model 9c1-9c3 and
the gamepad input path 9a5 and 9b3); the gamepad pages follow (9 sub-steps, about 3,600 Rust); 9f2 closes (about 300). Totals are unchanged by the split: about 12,585 C# in scope and about 15,800 Rust.

## Senders for command kinds 8-22: what each needs

From `## Handoff to step 9 (after 8i)` and `## 8i1 status` (4); the wire formats are `player.rs` 1807-1884.

| kind | name | UI out event | the sender supplies (facts) | gap before the sender can exist |
|---|---|---|---|---|
| 8 | CHEST_BUTTON | `ChestPanelOut.clicked_button` | button id only | none (record builder exists) |
| 9 | INV_SORT | `InventorySortOut` | flag: pending inventory actions | none |
| 10 | SHOP_BUY | `ShopPanelOut.buy` | shop slot, button, `stackSplit`, `superFastStack`, cursor override 2 | the client clocks must exist in the session (9e1) |
| 11 | CRAFT | none today | recipe index, button, `CraftWord` | the craft click is not a field of `CraftingPanelOut`: add it (9e2) |
| 12 | REFORGE | none today | price (low, high), `ReforgeWord` (menu open, cooldown, pending actions) | no reforge panel in `trs_ui`: port `Main.cs` 42446-42573 (9e2); needs decision 89 and op 14 |
| 13 | RESPAWN_SKIP | `YouDiedOut.skip_respawn_requested` | `AllowsRespawnTimerSkip`, the jump edge | none |
| 14, 15 | NPC_TALK, ELDER_SLIME_FREE | `NpcClick::Talk`, `ElderSlimeFree` | NPC slot, `TalkWord`, `FreeWord` | none |
| 16, 17 | HAIR_CHANGE, HAIR_BUY | `HairEvent` | style, colour, stylist, availability, price (decision 114) | none |
| 18 | DRESSER_APPEARANCE | `DresserEvent` | selector, voice variant, `DresserWord` | none |
| 19 | PYLON_TELEPORT | `PylonOut.click` | index in the v58 list, `listed` bit | none |
| 20 | EMOTE_PICK | `EmoteMenuOut::PickEmote` | emote id, the 27 unlock bits | none |
| 21 | SET_POWER | `CreativeMenuOut::SetPower` | power id, value (toggle, button, f32 bits), `PowerWord` | no slider-drag producer: one record per drag change (9e3); at most 4 records per tick |
| 22 | SACRIFICE | `SacrificeOut::Request` | item type, count, `SacrificeWord` | the request lacks the slot's stack: add it (9e3), read from `creative_sacrifice.rs` |

Not mapped (`UNMAPPED_ACTIONS`): chat send (net layer, 8e2m, step 13), NPC choices (`ButtonsOut.interact`, 8e3e), buff
removal (`BuffsOut.remove_request`). They stay with the steps that own the sink; the 9e3 collector keeps the UI event so a
later kind or net message can take it.

What feeds the sim's input words today, and what 9f1 builds: the sim's `controls` bits follow `TriggersSet.CopyInto`
(`Up`, `Down`, `Left`, `Right`, `Jump`, `Grapple` to `IN_HOOK`, `SmartSelect` to `IN_TORCH` when `!mouseInterface`, `SmartCursor`,
`QuickMount`, `QuickHeal`, `QuickMana`, `Dash`, `ArmorSetAbility`, `Inventory`, creative menu, the six map bits, `Throw`, and
`MouseLeft` / `MouseRight` to `IN_USE_ITEM` / `IN_USE_TILE` through the `blockMouse` and `mouseInterface` gates); `requests`
carries the quick buff and loadout requests, `REQ_USING_GAMEPAD`, `REQ_SMART_CURSOR_IS_USED`, `REQ_TOOL_MODE_*`,
`REQ_HOTBAR_LOCK_TOGGLE` (kind 1 uses it; no sender needed), `REQ_SHIFT_HELD`, `REQ_CONTROL_HELD`; `light_bits` carries
the client options. Today only the managed host fills them. The native session fills them from the trigger sets. The
parts of `CopyInto` that depend on player state (`delayUseItem`, `stressBall`, the `releaseLoadoutN` edges) are read in
9f1 against `player/u13_use.rs` and the player module's `Update_ReadInput` equivalent to settle which side runs them:
not established here.

## Tooling the checks need

Existing and reused: the pristine-parse test pattern of 8i1 (a test re-derives a list from `pristine/` and compares);
`Oracle.Input` and the `INPUT` log format (`Oracle.cs` 392-470) for a trigger-level replay; `StateSnapshot.Input`'s component list
(`PlayerInput.cs` 553-637 and `LockOnHelper.cs` 495-538) as the list of fields the dump must cover; `SimInput.Capture` (managed
host) as the reference producer of the sim's input words; the headless probe pattern (`UiLayoutProbe.cs`, `build-ui-layout-probe.sh`,
`ui_event_script.tsv`); the 8a draw recorder (`--mode ui-record`) for the lock-on plate; the `ui_commands.rs` registry tests.

NEW tooling (none exists; each is built in the sub-step named):
- **T1, raw-input probe (9a0).** A rewriter mode `input-raw` that routes the three XNA reads in `PlayerInput`
  (`Keyboard.GetState`, `Mouse.GetState`, `GamePad.GetState`, plus the one in `Main.GetInputText`) to a scripted source, and a
  headless probe (`csharp/spike/headless/InputProbe.cs`, built like the layout probe) that reads `input_script.tsv` (one row per tick: pressed key
  names, mouse x y wheel buttons, a gamepad block, focus flag, `WritingText`, the game-state flags of the caller struct)
  and prints one dump line per tick: the 60 triggers in `Current/Old/JustPressed/JustReleased`, `CurrentInputMode`,
  `UsingGamepad`, `MouseX/Y`, thumbsticks, `ScrollWheelDelta`, `WritingText`, cursor mode, counters, and per-sub-step
  extensions (instructions text, lock-on state, `GetInputText` result, `selectedItem`). The Rust harness in `trs_input` reads the
  same script and writes the same lines; `tools/input-check.py` diffs them (same line style as `trace_compare.py`). Vanilla
  is not edited by hand (only through the rewriter).
- **T2, FNA behaviour probe (9a0).** FNA sits on SDL3 (default backend; SDL2 only with `FNA_PLATFORM_BACKEND=SDL2`). A probe pushes synthetic SDL3 events (key down for each scancode under a
  chosen layout hint, wheel steps, a virtual joystick with scripted axes) and prints the XNA state FNA produces. It gives the
  table `SDL key to Keys`, the thumbstick and trigger dead zones, the wheel units, and the key-repeat behaviour, so 9a2 and 9b
  are built against measured values, not memory. The FNA source is not on this machine (searched under `/`); the probe
  needs no download.
- **T3, `UiLinkProbe` (9c1).** In vanilla, builds a fixture game state per screen (menu, inventory, chest, shop, crafting,
  options, each 8g screen), runs `UILinksInitializer.Load` and the page `UpdateEvent`s, and dumps every page's `LinkMap`
  (id, enabled, up, down, left, right, position) and the point sequence of a scripted direction list. It extends the 8a
  scenes with the gamepad flag set. Each page group (9c4-9c8) adds its fixtures. The Rust side prints the same lines.
- **T4, `InputProfileProbe` (9a3).** Runs `PlayerInput.Initialize`, dumps `Profiles` and `OriginalProfiles`, and runs `Load`
  and `Save` on a copy of a profile file; a Rust test does the same on the same copy and the bytes are compared.
- **Synthetic SDL tests (9b).** `push_event` on the SDL dummy video driver and a virtual joystick (`sdl3` 0.20 has both,
  from reading its source; not tried) give a check with no hardware.
- No check can use a real controller: the user's controller check waits for the playable client (10a).

## Mod-readiness (§10)

- **Triggers as a table (rule 1):** `KnownTriggers` and `TriggerNames` are a registry keyed by name (9a1), sized from the
  table, not from a constant. A mod adds a trigger with a default binding per input mode; the profile file stores unknown
  names unchanged and loads them back when the mod is present (vanilla drops unknown names, `KeyConfiguration.ReadPreferences`; the port keeps them: a recorded difference with no
  gameplay effect).
- **Bindings by name, not by index:** key configurations are `name -> list of input names`; the key names are XNA's, plus a mod namespace for new
  devices (rule 2).
- **Presets as data (rule 1):** the four presets are generated tables; a mod replaces or adds a preset.
- **Gamepad pages as a registry (rule 4):** each page is registered with its id, valid and enter events and its links as data
  plus closures (9c1); a mod adds a page and links it from a vanilla page's neighbours (ids from 10,000 are mine: confirm with the loader, step 14).
- **Senders as the command registry (rule 6):** the sender table is `ui_commands.rs`'s; a mod registers a sender for its
  command kind (kinds from 256) and a UI out event type; the vanilla senders are replaceable by name.
- **Input sources (rule 4):** `RawInput`, `GamepadState` and the text source are traits in `trs_input`, so a mod or a test can feed an
  input device the platform does not know.
- **Lock-on modes and cursor modes (rule 3):** the enum values are table entries with a dispatch point for the target rule.
- **Extension slots (rule 5):** none needed in the trigger sets (named, not indexed).
- **Subsystems stay separate:** the platform glue knows no bindings; the binding layer knows no SDL; the senders know no
  device.

## Expected engine-design differences (to announce when they happen)

- **Input is read at the tick, not per frame (design, no difference):** the state read at the start of each tick is the latest
  SDL state, as XNA's `GetState` is; the cursor is drawn from the tick's position (vanilla draws it at the update rate). Kept as vanilla; a
  higher-rate cursor is a later option. Announce if the render rate is ever used for the cursor.
- **Scroll wheel units:** SDL3 reports floats (touchpads and smooth wheels send fractions); XNA reports integers, 120 per notch. The
  port keeps the fractional remainder and passes 120-unit integers, so a smooth wheel scrolls slightly differently from FNA's
  rounding on the same hardware. Player-visible only on high-resolution wheels. Announce in 9b1.
- **Keyboard layout (D2):** a difference only if the user chooses scancodes.
- **Gamepad dead zones and hot-plug:** FNA's dead zone constants and the polling of four indices are replaced by SDL3
  events with the same constants (measured by T2) and the same "first connected" rule: no difference expected; a controller with a
  non-standard mapping (SDL3 gamepad database) can report different buttons than FNA's SDL2 database. Announce in 9b3 if T2
  shows any.
- **Text input:** committed text only (decision 127, already announced); the IME candidate panel and the composition string
  are absent. With an IME installed on Linux the OS may show its own popup.
- **Unknown binding names kept in the profile file** (mods), above.
- **Steam Deck mode absent** (decision: no Steam): the Deck runs as an ordinary gamepad and mouse.
- **Profile file path:** the shared vanilla path (D13); a difference only if the user picks a separate file.

## Risks

1. **Scope.** About 15.8k Rust in 26 stops; the gamepad pages (9c4-9c8) are 4.4k of it and cannot be checked against a real controller
   until 10a. Mitigation: the family is last and staged; the user can cut after any of them (D1).
2. **Facts about FNA are not on this machine.** The key mapping (keycode versus scancode), the dead zone constants, the wheel units and
   the key-repeat behaviour are unmeasured here. Mitigation: T2 measures them from the running FNA. If T2 cannot run
   (the install's FNA may not accept synthetic events headless), the values wait for a source read, which needs the user's go to download
   the public FNA source (reference only, as for 8h).
3. **The 4-record command limit.** `PlayerLocalInput` holds four records per tick. A fast click sequence, a gamepad quick
   craft with stack split and a slider drag can exceed it. 9e1 defines the overflow rule (carry to the next tick, never drop) as a test; making it larger is an ABI change (user decision).
4. **Client to sim gating values.** `mouseInterface` and `blockMouse` gate `IN_USE_ITEM`/`IN_USE_TILE` in `CopyInto`, and the sim also
   reads `mouse_interface` in two gates (`u13_use.rs` 817, `u1_body_a.rs` 747, `u20_mining.rs` 1026). With the managed host the record carries it;
   in the native session nothing feeds it. Either a new `requests` bit (D10) or the client gates the bits and those two sim gates
   stay at 0 (a difference). Found, not decided.
5. **Producer sites in ported draws.** 105 `SetPosition` and 184 `Shortcuts` sites across 30 files of `trs_ui` that were built without them. Each edit
   is small and defaults to nothing with no gamepad, but they touch many tested files (1,176 `trs_ui` tests).
6. **`UILinksInitializer` is code, not data.** Its closures rewrite links from game state each frame (`cp3.UpdateEvent` and 30 others).
   Generating the static graph is safe; the closures are hand ports and the check is per fixture state. States not in a fixture are unchecked.
7. **`input profiles.json` is the user's file.** A wrong write breaks vanilla's reading too. Every test uses a copy; the write
   path is checked byte for byte against vanilla's own save on a copy (9a3); the first write of the real file waits for the user's go.
8. **Focus and Wayland.** Clipboard, text input and key release on focus loss behave differently on Wayland and X11. Tested on
   the dummy driver and on the user's session only.
9. **No on-screen check of the gamepad UI** (the whole family) and no hardware check until 10a: link order equal to vanilla is a data
   check, not a feel check (focus cooldowns, stick repeat rates are ported but unfelt).
10. **Vanilla's tick structure.** `CopyInto` runs inside `Player.Update` and reads state the UI set in the previous draw (`mouseInterface`).
    The port uses the previous frame's UI output for the tick. Equal in sequence, different in thread timing once the sim thread exists (step 11).
11. **Part sizes.** 9c1 (1,370 with 520 generated) and 9a3 (1,100 with 450 generated) are over a half of their size as generated tables:
    the generator scripts and their checks are part of the stop.

Facts I could not establish while writing this plan: FNA's exact key mapping and dead zones (T2 measures them); the exact split of
`TriggersSet.CopyInto` between the client and the player module (9f1 starts by reading it); whether the `sdl3` 0.20 virtual joystick
and `push_event` calls work on the dummy driver (read in source, not run); the `ItemSlot` gamepad code outside 2989-3119 and 3965-4646
(about 27 lines mention the navigator or `UsingGamepad`; those are in the draw already ported, and are checked at 9c3); the
size of the F7-F9 diagnostics' text if they were ported (skipped by default).

## Decisions for the user

Plain language, one batch. The recommendation is first in each. The default in brackets is what the plan does until the user
answers; the sub-steps that wait say so in the table.

- **D1. What counts as "done" for step 9, and the gamepad level in 1.0.**
  (a) *Recommended:* step 9 is done on the data checks and the `TRS_INPUT=1` harness (the native client has no sim loop and no UI
  driver until 10a); the user's keyboard, mouse and controller play test runs at 10a; the gamepad UI is ported in full (all 31
  pages and the screen blocks), staged in five stops so you can stop after any. (b) A reduced gamepad set: menus, inventory,
  crafting, chests, shops only (about 3.5k Rust instead of 6.3k); the rest later. (c) No gamepad UI in 1.0: keyboard and mouse
  only; the gamepad moves to a later release (decision 127 said "add later"). [9a-9b, 9c1-9c3 are built whatever you answer; 9c4-9c8 wait.]
- **D2. Keyboard layouts.** The profile files store key names such as `W` and `Space`. (a) *Recommended:* map by the key's
  symbol, as vanilla's FNA does by default (to be confirmed by T2), so an AZERTY player's saved `Z` binding still works; for layouts with no
  Latin symbol fall back to the key position. (b) Map by key position (scancode): WASD works on every layout, but a saved binding
  from vanilla on AZERTY or Dvorak would move to another key. (c) Both, with a setting (a new config key). [(a)]
- **D3. Steam Input and the Steam Deck.** *Recommended:* absent (no Steam). The Deck's own controls show up as an ordinary
  gamepad and mouse; `UseSteamDeckIfPossible` stays false and the Deck-only branches in `PlayerInput` (about 12 sites) are not
  ported. Alternative: keep the branches behind a setting. [absent]
- **D4. Text input and IME.** Already decided (127): plain text. Confirm the behaviour on Linux: *recommended* text input is on only
  while a text box has focus, committed text only, no inline composition (acceptable with English only, decision 4). Alternative: show the
  composition string (needs a `HandleIME` port and the candidate panel, both dropped in 127). [plain]
- **D5. Rumble and haptics.** *Recommended:* none, vanilla has none. [none]
- **D6. Touch and mouse emulation.** *Recommended:* leave SDL's default (a touch screen acts as a mouse; vanilla has no touch
  code). [default]
- **D7. Default bindings on Linux.** *Recommended:* vanilla's four presets unchanged on every OS (the player's own file wins). Alternative: a Linux
  preset that avoids window-manager keys (Alt+Tab, Super, F11 under some desktops). [vanilla]
- **D8. Controller hot-plug.** *Recommended:* vanilla's rule: the first connected of four pads, switched by events when one is plugged or removed. Alternative:
  stay on the last pad used. [vanilla]
- **D9. `UILinksInitializer`: data or by hand?** (a) *Recommended:* a hybrid. The static page graphs (point ids, the four neighbours,
  page neighbours) are dumped from running vanilla and committed as generated tables, so they equal vanilla by construction; the
  state-dependent closures (`UpdateEvent`, `IsValidEvent`, special interaction text) are ported by hand. (b) All by hand, page
  by page (more code, more room for a slip). (c) A full source generator for the closures (not possible; the closures read game state).
  [(a)]
- **D10. How the senders reach the sim, and any input bit.** The commands go through the existing channel (kinds 1-22, four
  records per tick, no ABI change). Two points need your OK when 9f1 starts, because each is a new input bit (`requests` bits 17 and 18 are free):
  (a) *Recommended:* `mouseInterface` (the UI says the mouse is over it) as a bit, so the sim's three gates read it as vanilla does; (b) the client gates
  `IN_USE_ITEM` and `IN_USE_TILE` only and those three gates stay at 0 (a difference). Also `blockMouse` the same way (a bit or client-only). No snapshot bump is
  needed by any sub-step. If four command records per tick turns out too few, a larger channel is an ABI change and a separate question.
- **D11. Sub-step order.** *Recommended:* the order in "Dependency order": pure ports first, then SDL glue, then rebinding, senders and the
  session (keyboard and mouse complete), the gamepad pages last. Alternative: gamepad pages earlier if you want a controller first.
- **D12. A new crate and the JSON reader.** (a) *Recommended:* a new workspace crate `trs_input` (pure Rust, no SDL; the
  platform crate stays the only SDL user), and a small hand-written JSON reader and writer for the two settings files (no new
  dependency, as `trs_client/audio.rs` does for `config.json`). (b) Add `serde_json` (a new dependency, needs your OK each time). [(a)]
- **D13. Where the Rust game writes `input profiles.json`.** *Recommended:* the same file vanilla uses (`~/.local/share/Terraria/`), so bindings carry over
  (decision 130). During development every run uses a copy (`TRS_INPUT_PROFILES=path`); the real file is first written by the shipped
  client. Alternative: its own file (bindings start fresh once). [same file]
- **D14. XNA name tables committed.** *Recommended:* commit the generated `Keys` and `Buttons` tables (names and numbers only; they are the
  format of your saved files). Alternative: regenerate from your install and gitignore them, as the collation table is. [commit]
- **D15. Developer hotkeys.** *Recommended:* port F10 (frame rate), F11 (hide UI, decision 19) and Alt+Enter (fullscreen); do not port F7 (graphics
  diagnostics), F8 (network diagnostics) or Shift+F9 (cycle lighting mode, which the settings screen already offers). [as recommended]
- **D16. Reforge (kind 12).** Needs your answer to decision 89 and CALL op 14 (open since 8d6d): *recommended:* approve op 14 so the reforge click is
  native, or keep the reforge managed and skip the kind 12 sender (the click then stays in the managed host until 10b). [9e2's reforge half waits]

## Handoff to step 9 (read before 9a0)

Step 9 inherits plan 70's `## Handoff to step 9 (after 8i)` unchanged. Added by this plan: the new crate and the files it creates are
listed per sub-step above; each sub-step ends with a status section in this file ("9aN status"), the check it has and has not
run, its commit, and "Not run". After 9f2 the Handoff to step 10 states: the functions the layer driver and the sim loop call
(`controls_from_triggers`, the feeds, the sender collector, the navigator update), the caller values they need from the snapshot,
and the play-test script.

## 9a0a status (2026-12-17)

Code commit f7ca364 (explicit paths). This status: a second commit. Scope as the split table says: T1 only, no vanilla change.

**Files**
- `rust/crates/trs_input/` (new workspace crate, no dependency; `Cargo.toml`, `src/lib.rs`, `src/replay.rs`); `rust/Cargo.toml` (member added), `rust/Cargo.lock` (the crate's entry only).
- `csharp/common/PortDiag/InputRaw.cs`: the seam. `KeyboardGetState()`, `MouseGetState()`, `GamePadGetState(PlayerIndex)`; each returns the real XNA state when its source (`KeyboardSource`, `MouseSource`, `GamePadSource`) is null, so the game is unchanged. `LastKeyboard`, `LastMouse`, `LastGamePadOne` record what was returned.
- `tools/rewriter/Rewriter.cs`: mode `input-raw` (usage line, mode check, dispatch, `RewriteInputRaw`, `IsXnaInputRead`, `InputRawName`). It refuses to apply when a site count differs from the expected one (PlayerInput.cs 6; Main.cs GetInputText 1). `tools/rewriter/build.sh` builds it (0 errors).
- `csharp/spike/headless/InputProbe.cs`: the vanilla probe (`InputProbeProgram`). Reads `INPUT_SCRIPT`, sets the sources per tick, sets `FocusHelper.IsSelectedApplication`, runs `PlayerInput.Initialize` once and `PlayerInput.UpdateInput` per tick, prints one line per tick. Its save path is `<cwd>/save`, so it reads no real profile.
- `tools/build-input-probe.sh`: copy of the draw probe's script with the entry point `InputProbeProgram` and output `reports/input-probe/`. Written, not run.
- `tools/input-check.py`: compares a Rust dump with a vanilla dump; the Rust side defines the fields that must match, vanilla-only fields are counted as skipped; exits 0 equal, 1 first difference, 2 usage or parse error.
- `tools/input-check/script1_keyboard.tsv`, `script2_mouse.tsv`, `script3_mixed.tsv`: 10 ticks each.

**Script format (`input_script.tsv`, the parser is `trs_input::replay::parse_script`)**
Header line (tabs): `tick focus keys mouse_x mouse_y wheel buttons pad pad_buttons lx ly rx ry lt rt`. Rows: tick from 0 without gaps; focus `0`/`1`; keys and pad buttons as comma-separated XNA `Keys` / `Buttons` names or `-`; mouse x, y; wheel as the cumulative `ScrollWheelValue`; buttons five characters `0`/`1` in the order Left, Right, Middle, XButton1, XButton2; pad `0`/`1` (when 0 the pad columns must be `-` and zero); sticks in -1..1, triggers in 0..1. `#` lines and blank lines are skipped.

**Dump line (one per tick; the Rust side prints the raw part, the probe prints raw plus vanilla)**
`tick= focus= keys= mouse=x,y wheel= buttons= pad= padbuttons= sticks=lx,ly,rx,ry triggers=lt,rt`, then from the probe only: `mode= cursor= writing= pmouse= pscroll= psticks= cur= old= jp= jr=` (the four trigger strings are one character per `PlayerInput.KnownTriggers` name, in that list's order). Names sorted by byte order; floats `F3` (C#) and `{:.3}` (Rust). The raw part is what `PlayerInput` received from the routed reads (the `Last*` records), so a mismatch shows a routing fault.

**Tests and checks run**
- `timeout 100 cargo test --release --lib -p trs_input`: 10 passed, 0 failed (header and column count, sorted names, mouse button order, gamepad row, gap in ticks, bad header, bad buttons, flags and ranges, the format's fixed tokens, a disconnected pad prints zeros, the three checked-in scripts parse as 10 ticks each).
- `cargo build --release --workspace` (from `rust/`): Finished, no error. The warnings are in other crates; `trs_input` has none.
- `tools/build-server.sh`: csc exit 0, errors=0 (warnings=710, as before). `tools/build-host.sh`: csc exit 0, errors=0 (warnings=715). Both compile the new shim (`csharp/common`).
- `python3 tools/input-check.py` on two hand-written dumps (scratch folder, not in the repo): an equal pair exits 0 (18 fields compared, 20 vanilla-only skipped); a pair that differs at tick 1 in `keys` exits 1 and prints `tick 1 field keys: rust '-', vanilla 'A'`; one argument exits 2.
- Rewriter dry runs (no `--apply`): `--rsp build-server/refs.rsp --mode input-raw` gives PlayerInput.cs 6 hooks and Main.cs GetInputText 1 hook, 7 in 2 files; `--rsp build-host/refs.rsp` gives the same 7. Server and host trees are unchanged (the dry run writes nothing).

**Not run (written, checked by reading only)**
- The probe: `tools/build-input-probe.sh` not run, `InputProbe.cs` not compiled, no probe run, no vanilla dump. The probe calls vanilla API names I checked by grep (`PlayerInput.Initialize`, `UpdateInput`, `SettingsForUI.CurrentCursorMode`, `KnownTriggers`, `FocusHelper.IsSelectedApplication`, the `DrawProbeGame` class); a compile error is possible until the user's go runs the build script.
- `input-raw --apply`: never run on `server/`, `host/` or any real tree. The probe's routing takes effect only after the user's go.
- Idempotency is NOT verified by a run. I tried the test on scratch copies of `server/Terraria/GameInput/PlayerInput.cs` and `server/Terraria/Main.cs` (apply, apply, dry run, compare): the command was denied by the auto-mode permission classifier, and I did not retry or work around it. By construction a second apply finds nothing: the replaced nodes are `global::...InputRaw.*GetState` member accesses, which `IsXnaInputRead` (a plain `Keyboard`, `Mouse` or `GamePad` identifier with `GetState`) does not match. Needs the user's OK to run the copy test.
- The FNA source read (9a0b) and T2: not in this sub-step.

**Gaps (found while writing; for the user)**
1. `Main.cs` 18584 (`DoUpdate_HandleInput`, `keyState = ... Keyboard.GetState()`) in pristine, 18754 in the host tree, is not routed: the brief names only `Main.GetInputText`, and the mode routes only what it names. The probe mimics that read itself (the same line, through `InputRaw.KeyboardGetState`). Decision needed: route it too (one more site in Main.cs, a new count of 2) or keep it out.
2. The probe's focus is set directly on `FocusHelper.IsSelectedApplication`; the script has no game-state columns yet (the caller struct of 9a4: `Main.gameMenu`, `playerInventory`, talk NPC, sign, chest, `ingameOptionsWindow`). They come with 9a4 as the plan says.
3. The Rust side prints only the raw part; the vanilla trigger, mode and processed-mouse fields are compared from 9a4 on.
4. Only pad index one is scripted (the probe returns a disconnected state for the other three; `Last*` records index one only).
5. Gap in the first script's count check: the rewriter's `Expected` counts (6 and 1) are fixed. A future FNA or vanilla change to those lines makes the mode refuse, by design.

**Vanilla differences:** none. Nothing is applied, and the shim returns the real XNA state when no source is set.

**Caller inputs and outputs:** the probe takes `INPUT_SCRIPT`; the Rust side takes script text and returns `Vec<RawTick>`, the dump is `format_dump`. The shim's public surface is the three sources and three `Last*` fields above.

**Client-kept structs:** none.

**Open questions for the user**
- Route `Main.cs` 18584 (client) and 18754 (host) in `input-raw` as well (gap 1)?
- OK to run the idempotency copy test (scratch copies only, no change to `server/` or `host/`)? The permission classifier blocked it in this run.
- OK to build and run the probe (`tools/build-input-probe.sh`, then a dump of `tools/input-check/script1_keyboard.tsv`)?

**Handoff to 9a0b (T2, FNA behaviour probe):** no dependency on this sub-step's code. The next sub-step can start on the user's go. 9a1 can reuse `trs_input` (the crate and its `replay` module are in place; add the data model next to `replay`) and the probe's trigger output format.

## 9a0b status (2026-12-17)

Code commit babe115 (explicit paths). This status: a second commit. Scope as the split table says: T2 only, no Rust code
change (only `rust/crates/trs_input/src/fna_facts.md`, a markdown file in the crate's source folder), no vanilla change.

**Files**
- `csharp/spike/headless/FnaProbe.cs` (new): the T2 probe, entry `Terraria.PortDiag.FnaProbeProgram`. Pushes synthetic
  SDL3 events (libSDL3.so.0 P/Invoke, offsets read from `/usr/include/SDL3`), drives FNA through the public
  `Game.Tick()`, reads `Keyboard`, `Mouse`, `GamePad` (virtual pad by `SDL_AttachVirtualJoystick`), and prints one line per
  row (see the output format below).
- `tools/build-fna-probe.sh` (new): standalone csc build of that one file against the game's `work/*.dll` references.
  Output `reports/fna-probe/FnaProbe.exe`. Modelled on `build-input-probe.sh` but without the host tree (no rewriter).
- `rust/crates/trs_input/src/fna_facts.md` (new): the FNA source read in own words (revision, licence, tables, quirks).

**Output format (the probe prints; the measured column is filled only at the go)**
- Run header: `# fna_probe run layout=<keycode|scancode> sdl=<SDL_GetVersion> backend=<SDL3|SDL2> keycode_options=<default|value>`
- Column header: `# columns: FNA_PROBE section label source measured verdict`
- Rows: `FNA_PROBE<TAB>section<TAB>label<TAB>source=<v><TAB>measured=<v><TAB>verdict=<agrees|differs|no-measure|error>`.
  Sections: `key` (SDL key to `Keys`, one row per key in `KeyRows`), `deadzone.independent|circular|none` (left stick X at
  raw 0, 4000, 9830, 16384, 32767), `stick_bit`, `trigger.independent`, `trigger.button_bit`, `button`, `gamepad`
  (attach), `wheel` (steps 1, 0.5, 0.5, -1: 120, 180, 240, 120), `repeat` (Backspace press and repeat), `text` (U+00E9,
  U+1F600), `focus` (key held across focus loss).
- The `source` column is computed by the probe from the FNA formulas and constants (ee5f78d), not typed in by hand, except
  the key rows (values from `KeyRows`, from the FNA tables) and the focus and repeat expectations (from the source read).
- Floats print `F4`; they agree when within 0.0005.
- Layout runs: `FNA_PROBE_LAYOUT=keycode` (default) and `scancode` (sets `FNA_KEYBOARD_USE_SCANCODES=1`). Two runs are needed.

**Checks run**
- `cargo build --release --workspace` (from `rust/`): Finished, no error (`trs_client` warnings, as before; `trs_input`
  none). Nothing Rust changed, so no unit test was run.
- `bash -n tools/build-fna-probe.sh`: ok.
- No C# build: the brief's allowed checks do not include the probe build (it is written, not compiled).

**Not run (written, checked by reading only)**
- `tools/build-fna-probe.sh` not run; `FnaProbe.cs` not compiled. Risks to check at the build: Mono BCL API names in the
  probe (`BitConverter.GetBytes`, `Enum.Parse`, reflection on `GamePadButtons.buttons`), the `DllImport` bool marshalling,
  and whether `Game()` plus `Tick()` need a graphics device headless (the probe catches the exception and prints
  `error probe-setup needs=...`).
- No probe run, no virtual joystick attached, no measured value. All `measured=` values are pending.
- Key repeat rate: not measurable with synthetic events; the probe does not claim it.

**FNA source read (reference only): revision and licence**
- github.com/FNA-XNA/FNA at `ee5f78df57d5f76fe48991ad99bff92b9eac2c91` (master, 2026-12-01). Licence MS-PL, from each
  file header; the repository's `LICENSE` path returned 404 and was not fetched.
- Files read: `src/Input/Keyboard.cs`, `Mouse.cs`, `GamePad.cs`, `GamePadState.cs`, `GamePadThumbSticks.cs`,
  `GamePadTriggers.cs`, `Keys.cs`, `TextInputEXT.cs`, `Game.cs`, `src/FNAPlatform/FNAPlatform.cs`,
  `SDL2_FNAPlatform.cs`, `SDL3_FNAPlatform.cs`. Summary tables in `fna_facts.md`.

**Findings that change the plan (for the user)**
1. **The game's default backend is SDL3, not SDL2.** `FNAPlatform.cs` picks SDL3 unless `FNA_PLATFORM_BACKEND=SDL2`; the
   staged `terraria-reference/runtime/FNA.dll.config` maps `SDL3` to `libSDL3.so.0`; the staged `FNA.dll` contains
   `SDL3_FNAPlatform`. Plan 71 says SDL2 in T2, 9b and D2. The probe targets SDL3; the 9b tests must too. (The machine
   has `/usr/lib/libSDL3.so.0`.)
2. **D2 (keyboard layouts), checked against the source.** Option (a), map by symbol, is FNA's default: keycode lookup,
   scancode only with `FNA_KEYBOARD_USE_SCANCODES=1`. The "scancode fallback for non-Latin layouts" is not FNA behaviour:
   an unmapped keycode gives `Keys.None`. SDL3's default `SDL_KEYCODE_OPTIONS` (`french_numbers,latin_letters`) already
   gives Latin letters on non-Latin layouts. A fallback that FNA does not have is a vanilla difference and must be
   announced if built. Needs the user's answer.
3. **Thumbstick direction bits use the dead zone twice** (source read, GamePadState.cs): the processed stick value is
   tested against the dead zone again. Raw values must exceed about 0.4217 (left) or 0.4600 (right) before the direction
   bit is set, not 0.2395 and 0.2652. Triggers: raw above about 0.2215 before the trigger bit. Plan 71 9b3 must port this
   quirk (vanilla sees FNA's bits), and T2 measures it.
4. **Focus loss does not release keys in FNA.** `WINDOW_FOCUS_LOST` only sets `IsActive = false` (source read). Plan 71
   9b1 says "focus loss releasing all keys and buttons": that is a vanilla-vs-FNA question for the user. T2 measures it.
5. **Wheel**: `ScrollWheelValue` accumulates `y * 120` as a float and is truncated when read (consistent with 9b1's
   "fractional remainder kept"). SDL3 also has `integer_y`; FNA does not use it.

**Vanilla differences:** none in code. Findings 2 to 4 are candidate differences, decided by the user.

**Open questions for the user**
- Go to build and run T2 (`tools/build-fna-probe.sh`, then the two layout runs in a scratch folder, per the recipe in the
  script header). Needs the host the game uses for `runtime/Terraria`; `mono` is not on PATH here.
- D2: keep FNA's behaviour (keycode, `None` when unmapped), or add the position fallback (a difference to announce)?
- Focus loss: release keys and buttons (vanilla's expectation in 9b1) or keep FNA's behaviour?

**Handoff to 9a1 and 9a2:** the probe's measured table decides the `SDL key to Keys` table (9a2). Until the user's go, 9a2
uses the source-read values from `KeyRows` and marks them as unverified. 9a1 (data model) does not depend on T2.

## Answers after the FNA read (user, 2026-12-17; supersede the text above where they differ)
Source: `rust/crates/trs_input/src/fna_facts.md` (FNA revision `ee5f78d`, MS-PL, reference only) and `## 9a0b status`.
- **SDL3, not SDL2.** The game's FNA runs on SDL3 by default; T2, 9b and D2 target SDL3 (the 9b tests too).
- **D2 changed: "Match vanilla exactly".** Keys map by key symbol (keycode) as FNA does; an unmapped keycode gives `Keys.None`. There is NO scancode fallback (it was not FNA behaviour). FNA sets no keyboard-layout hint, so the port sets none either and leaves SDL3's own default `SDL_KEYCODE_OPTIONS` (`french_numbers,latin_letters`) in force: that is the same behaviour vanilla has, not an addition. 9a2 builds the keycode map only (the scancode table is not built); 9b1 passes the keycode.
- **Focus loss: "Match vanilla".** Keys are NOT force-released on focus loss (FNA only sets `IsActive=false`). 9b1 does not release keys on focus loss; the existing `delayUseItem`/focus rules of vanilla stay as ported.
- **Stick and trigger double dead zone: port as vanilla** in 9a5 and 9b3: the thumbstick direction bits and trigger bits test the already-processed value against the dead zone again (a raw left stick must exceed about 0.4217, right about 0.4600, trigger about 0.2215 before the bit sets).
- **Probes:** `InputProbe` (T1) and `FnaProbe` (T2) are compiled and run at the 9f1 checkpoint, not before. The idempotency test of `input-raw` on scratch copies (never `server/` or `host/`) is allowed; if the classifier blocks it, the user approves it in the session.
- **`Main.DoUpdate_HandleInput` keyboard read** (Main.cs 18584 client, 18754 host) goes to 9b2 (the window hotkeys), routed through `input-raw` there.

## 9a1 status (2026-12-17)

Code commit 754b5bf (explicit paths). This status: a second commit. Scope as the split table's row 9a1 (not split): the
small enums, `TriggerNames`, `KnownTriggers`, `TriggersSet` 1-781, `TriggersPack`, `KeyConfiguration`. No vanilla change,
no snapshot, no input bit, no CALL op, no new dependency.

**Files**
- `tools/gen-input-triggers.py` (new): writes and checks the two generated files. Reads `pristine/Terraria/GameInput/`
  `TriggerNames.cs` 1-124, `TriggersSet.cs` 1-781 (the 60 bool properties with their `KeyStatus` keys) and `PlayerInput.cs`
  229-237 (`KnownTriggers`). Stops on any mismatch (property keys not equal to `KnownTriggers` as a set, duplicates, a
  name that is not a `TriggerNames` value). `--check` re-derives and compares; it prints `up to date`.
- `rust/crates/trs_input/src/trigger_names.rs` (generated, 60 constants and `ALL` pairs of C# identifier and value).
- `rust/crates/trs_input/src/triggers_gen.rs` (generated, 120 accessor functions (60 getters, 60 setters) plus `KNOWN_TRIGGERS: [&str; 60]`).
- `rust/crates/trs_input/src/triggers.rs` (new, hand-written): `OrderedMap<V>` (insertion-ordered; `get`, `get_mut`, `add`
  (Dictionary.Add, panics on duplicate), `set` (indexer set), `clear`, `keys`, `iter`, `values_mut`, `Index` (panics on a
  missing key, as C# throws)); `TriggersSet` (`key_status`, `latest_input_mode`, `used_movement_key` = true,
  `hotbar_scroll_cd`, `hotbar_hold_time`; `key_bool`, `set_key_bool`, `directions_raw`, `reset`, `clone_from_set`,
  `setup_keys`, `navigator_directions`); `NavigatorContext` (caller struct); `TriggersPack` (`initialize`, `reset`,
  `update`); `compare_diffs`.
- `rust/crates/trs_input/src/enums.rs` (new): `InputMode` (5), `CursorMode` (2), `PresetProfiles` (5); discriminants equal
  the C# order; `name()` and `from_name()`.
- `rust/crates/trs_input/src/key_config.rs` (new): `KeyConfiguration` (`key_status: OrderedMap<Vec<String>>`,
  `do_grapple_and_interact_share_the_same_key`, `setup_keys`, `process_key`, `copy_key_state`, `read_preferences`,
  `write_preferences`).
- `rust/crates/trs_input/src/lib.rs` (module list and doc), `rust/crates/trs_input/Cargo.toml` (comment only).

**Mapping decisions**
- C# `Dictionary` enumerates in insertion order here (no removals in vanilla), so every dictionary is an `OrderedMap`.
- Trigger accessors are generated from the getter key literal, not from the property name. Three differ on purpose:
  `DpadMouseSnap1..4` read `"DpadSnap1..4"`, `OpenCreativePowersMenu` reads `"ToggleCreativeMenu"`. The Rust names are
  `dpad_mouse_snap1` and `open_creative_powers_menu`; the key strings are the profile-file names.
- `TriggerNames` constants keep their C# identifier (`DPAD_MOUSE_SNAP1`) and their value (`"DpadSnap1"`).
- `CloneFrom` clears `LatestInputMode` and does not copy it (vanilla quirk, kept and tested). `Reset` keeps
  `LatestInputMode`, `UsedMovementKey` and the two hotbar counters (kept and tested).
- `Processkey` takes `Main.gameMenu || Main.ingameOptionsWindow` as a bool argument `game_menu_or_options`.
- `GetNavigatorDirections` takes `NavigatorContext` (`Main.gameMenu`, `ingameOptionsWindow`, `editChest`, `editSign`,
  `playerInventory`, `talkNPC != -1`, `PlayerInput.CurrentProfile.UsingDpadMovekeys()`); the `Vector2` results are `(f32, f32)`.
- Missing keys: C# indexer throws `KeyNotFoundException`; the port panics with the same meaning (only `setup_keys`-built
  sets reach these paths in vanilla).

**Tests and checks run**
- `cargo build --release --workspace` (from `rust/`): Finished, no error; `trs_input` builds with no warnings.
- `timeout 100 cargo test --release --lib -p trs_input`: 38 passed, 0 failed (was 10 before 9a1). New tests: enum
  discriminants and name round trips (2); `OrderedMap` order and indexer semantics, duplicate `add` panics (2); `setup_keys`
  order and values; accessor read and write (MouseLeft, DpadSnap1, ToggleCreativeMenu); reading an unknown key panics;
  `reset` keeps the other fields; `clone_from_set` keeps the quirk; `directions_raw`; the navigator menu rules (menu keys
  count only under the rules; raw keys always count); `TriggersPack` just pressed and released over four ticks;
  `compare_diffs` resets the bearer first; `KeyConfiguration`: setup, `process_key` (bound key, unbound key, menu rule,
  HotbarPlus counts as movement), `copy_key_state`, the Grapple/MouseRight rule (first Grapple key only), read and write
  preferences (order, MouseLeft and Inventory defaults added last, round trip); `trigger_list_and_names_equal_the_csharp_source`
  re-derives the names, the 60 getter keys and `KnownTriggers` order from `pristine/` (skipped when the folder is absent);
  every accessor in `triggers_gen.rs` reads a known trigger.
- `python3 tools/gen-input-triggers.py --check`: `ok` for the three checks, `up to date`.

**Not run**
- No probe, no oracle, no vanilla dump, no hash. The T1 probe (`InputProbe`) prints the same `KnownTriggers` names; its
  comparison waits for 9a4 (the mode and mouse fields) and the 9f1 checkpoint, as the plan says.
- `CopyInto` and `CopyIntoDuringChat` (TriggersSet.cs 782-927, they take a `Player`) and `ShouldLockTileUsage` /
  `IsInputFromGamepad` (927-945) are outside the 1-781 range of this row and are not ported here.

**Caller inputs and outputs**
- Inputs: a `TriggersSet` or `TriggersPack` from the caller; `NavigatorContext`; `Processkey` takes the key name as
  `&str` (the 9a2 tables supply it), the `InputMode`, and the game-menu bool.
- Outputs: `(f32, f32)` directions, the `KeyConfiguration` write result as an `OrderedMap<Vec<String>>` for 9a3's
  JSON writer.

**Client-kept structs:** none. (`TriggersSet` is per-tick input state of the client; it does not enter the snapshot.)

**Gaps and open questions**
1. `TriggersSet.CopyInto(Player)` and `CopyIntoDuringChat(Player)` (782-927) are not in the 9a1 row. They write the
   player's `controlUp` and similar fields, so they belong with the sim's input feed (9f1 or step 10). Which sub-step takes
   them? (Not decided by the plan; I did not guess.)
2. `ShouldLockTileUsage` and `IsInputFromGamepad` (927-945) use `PlayerInput.UsingGamepad` and the input mode; they are
   small and can go with 9a4 unless you want them here.
3. The `TriggerNames` constant identifiers keep C#'s spelling (`DPAD_MOUSE_SNAP1`); no decision needed, noting it.

**Vanilla differences:** none.

**Handoff to 9a2 and 9a3:** `trs_input` now has the trigger data model. 9a2 adds the `Keys` and `Buttons` tables next to
`enums.rs` (the `KeyConfiguration` key names are compared as strings; no table is needed here). 9a3 uses
`KeyConfiguration::read_preferences` and `write_preferences` with `OrderedMap` for the JSON reader and writer, and
`PlayerInputProfile` builds on `TriggersSet` and `KNOWN_TRIGGERS`. Regenerate `triggers_gen.rs` and `trigger_names.rs` with
`python3 tools/gen-input-triggers.py` only if the C# changes; the test in `triggers.rs` fails first if they drift.

## 9a2 status (2026-12-17)

Code commit 9f0d591 (explicit paths). This status: a second commit. Scope as the split table's row 9a2 (not split), with
D2 as answered on 2026-12-17 (keycode only, no scancode table, no scancode fallback). No vanilla change, no snapshot, no
input bit, no CALL op, no new dependency.

**Route taken: the FNA source, not the DLL reflection.** The brief's reflection route is not runnable here: `mono` is not on
PATH, and the game's `FNA.dll` is hosted by the Mono runtime, so the reflection probe cannot run in this session. This is the
brief's fallback, and nothing was worked around. The names and values come from FNA's `src/Input/Keys.cs`, `Buttons.cs`,
`ButtonState.cs` at revision `ee5f78df57d5f76fe48991ad99bff92b9eac2c91` (MS-PL, reference only; raw files read, no copy kept
in the repo). The DLL cross-check is written, not run: `tools/gen-input-tables.sh` and
`csharp/spike/headless/InputTablesProbe.cs`.

**Files**
- `tools/gen-input-tables.py` (new): reads the four FNA files (fetched into `reports/fna-src/<revision>/` when missing, or
  `--fna-dir`) and the SDL3 headers (`--sdl-include`, default `/usr/include/SDL3`: `SDL_keycode.h`, `SDL_gamepad.h`), and writes
  `xna_gen.rs`. It stops on any count or parse mismatch (160 enum lines in Keys; 130 `INTERNAL_keyMap` entries; 21 gamepad
  blocks; a duplicate keycode or value). `--check` re-derives and compares; `--dll-dump FILE` compares a reflection dump.
- `rust/crates/trs_input/src/xna_gen.rs` (generated, 948 lines): `Keys` (160 variants, `#[repr(i32)]`, `ALL`, `name`,
  `from_name`, `value`, `from_value`), `ButtonState` (the same shape), `BUTTON_NAMES` (31 `(name, bit)`), `SDL_KEYCODE_KEYS`
  (130 `(u32 keycode, Keys)`, sorted), `SDL_GAMEPAD_BUTTON_NAMES` (SDL3 names and values, INVALID and COUNT left out),
  `SDL_GAMEPAD_BUTTON_BITS` (21 `(sdl button, Buttons bit, needs big-button capability)`).
- `rust/crates/trs_input/src/xna.rs` (new, hand-written): `keys_from_sdl_keycode`, `gamepad_buttons_for(sdl_button,
  has_big_button)`, `button_name`, `button_from_name`, `GAMEPAD_LOOP_SKIP_MASK = 0x7FE0_0000` (2145386496), and 11 tests.
- `rust/crates/trs_input/src/lib.rs`: the two modules and the doc lines.
- `tools/gen-input-tables.sh` (new, not run): builds `InputTablesProbe` with the SDK's csc (as `build-fna-probe.sh` does),
  runs it under `$MONO` (default `mono`) on a scratch copy of `runtime/FNA.dll`, then runs `--dll-dump`.
- `csharp/spike/headless/InputTablesProbe.cs` (new, not compiled): prints `KEY|BUTTON|STATE <name> <value>` by reflection on
  the FNA assembly.

**Tests and checks run**
- `python3 tools/gen-input-tables.py --check`: `up to date: 160 keys, 31 buttons, 130 keycode entries, 21 gamepad blocks`.
- `cargo build --release --workspace` (from `rust/`): exit 0; no warning from `trs_input`.
- `timeout 100 cargo test --release --lib -p trs_input`: 49 passed, 0 failed (38 before 9a2; 11 new): every `Keys` value and
  name round trips (160), every `Buttons` name and bit round trips (31, each one bit), `ButtonState` 0/1, the mask literal
  (`2145386496` = `0x7FE00000`, with the stick, trigger and paddle bits on the right side of it), 42 keycode spot checks
  (letters, digits, space, Enter, Escape, Back, Tab, the arrows, keypad 0 and Enter, F1, F12, F24, the modifiers, the
  locks, the navigation keys, the OEM keys), the six character entries (`²`, `|`, `+`, `ø`, `æ`, `é`), unmapped keycodes
  (`SDLK_UNKNOWN`, `0x7FFFFFFF`, a scancode value with no entry) give `Keys::None`, the keycode table is sorted and unique,
  the gamepad map for every mapped SDL3 button, `MISC1` with and without the big-button capability, and every unmapped
  SDL3 button (GUIDE, MISC2 to MISC6) gives 0.
- Self-test of `--dll-dump` (scratch files, not in the repo): a dump made from the generated tables agrees (exit 0); the same
  dump with one value changed fails with `KEY differs` (exit 1). This tests the comparison code, not the DLL.

**Not run**
- `tools/gen-input-tables.sh` and `InputTablesProbe.cs`: not compiled, not run (no mono host). Before the user's go, the
  probe's Mono BCL calls (`Enum.GetNames`, `Enum.Parse`, `Convert.ToInt64`, `Assembly.LoadFrom`) are standard, and the csc
  references are the ones `build-fna-probe.sh` uses.
- The T2 comparison (the expected `Keys` for each synthetic SDL key against FNA's measured output): T2 is not run, so the
  keycode table is checked against FNA's source text only, not against a measured FNA run.
- The fetch path of the generator (no network fetch was made; the run used the four files saved in the scratch folder).
- The scancode table (`INTERNAL_scanMap`): not generated, on purpose (D2, 2026-12-17).

**Spot check note.** `fna_facts.md` lists only the odd keycode entries (`²`, `|`, `+`, `ø`, `æ`, `é`, `SDLK_LESS`), not the
whole table. The 42 spot checks are therefore against FNA's `INTERNAL_keyMap` lines (the SDL3 backend, same file as the
generator) and the SDL3 header values, not against `fna_facts.md` alone.

**Caller inputs and outputs**
- Inputs: an SDL3 keycode (`u32`, the `SDLK_*` value) and an SDL3 gamepad button (`u32`, `SDL_GamepadButton` value) plus the
  controller's big-button capability (`bool`). No SDL type.
- Outputs: `Keys` (`Keys::None` when unmapped); `u32` `Buttons` bits (0 when FNA does not map the button); names and values
  for the profile files (`Keys::from_name`, `button_from_name`).
- For 9b1: `keys_from_sdl_keycode` takes the keycode. For 9b3: `gamepad_buttons_for` with the capability flag. For 9a5: the
  `GAMEPAD_LOOP_SKIP_MASK`.

**Client-kept structs:** none. (The tables are constants.)

**Vanilla differences:** none. The tables are unused by the sim until 9a4/9a5 and the 9b glue.

**Gaps and open questions**
1. The plan row and the split table cite `PlayerInput.cs` 1047 for the mask; in this pristine tree the literal is at line 1028
   (`int num = 2145386496;`), and the loop reads the buttons from there on. Plan text not changed here; the code uses the literal.
2. The reflection cross-check is still owed (see Not run). The generated names come from the source at the pinned revision;
   they equal the DLL only if the installed `FNA.dll` was built from that revision. The T2 probe prints the SDL version and
   would show a mismatch in the key rows.
3. `SDL_GAMEPAD_BUTTON_NAMES` includes SDL3's MISC2 to MISC6 (values 21 to 25). FNA maps none of them, so they give 0.
4. The keycode `SDLK_LESS` (`<`, 0x3C) maps to `OemBackslash` in FNA, which is kept as written.

**Handoff to 9a3 and later**
- 9a3a and 9a3b: the profile file stores `Keys` and `Buttons` names; use `Keys::from_name` and `button_from_name` for loading,
  `name()` for saving. A name that is not in the table is a load error in the port only if vanilla fails on it (check
  `PlayerInputProfile` when it is built; not decided here).
- 9a4: `keys_from_sdl_keycode` is not used there; the `Keys` values feed `KeyConfiguration`, which compares names as strings
  today (9a1).
- 9a5: `GAMEPAD_LOOP_SKIP_MASK` and `Buttons` bits for the button loop; the double dead-zone test (fna_facts.md) is 9a5's.
- 9b1/9b3: call `keys_from_sdl_keycode` and `gamepad_buttons_for` from `trs_platform`; no scancode path.
- To regenerate: `python3 tools/gen-input-tables.py` (fetches the FNA files if `reports/fna-src/<revision>/` is missing); check
  with `--check`; the cross-check with `tools/gen-input-tables.sh` on the user's go.

## 9a3a status (2026-12-17)

Code commit f9fe589 (explicit paths). This status: a second commit. Scope as the split table's row 9a3a:
`IO/Preferences.cs` 1-235 and `GameInput/PlayerInputProfile.cs` 1-367. No vanilla change, no snapshot, no input bit, no
CALL op, no new dependency (D12: hand-written JSON). C# not touched: no build script run.

**Files**
- `rust/crates/trs_input/src/preferences.rs` (new, 802 lines): `Value` (Null, Bool, Int (C# long), Float (C# double),
  Single (C# float), Str, Array, Object(OrderedMap)); `read_json` (strict JSON: no comments, no trailing commas; a repeated
  name keeps its first position and takes the last value); `write_json` and `write_object` (Newtonsoft `Indented` layout:
  2 spaces, `": "`, LF, no trailing newline, `[]` and `{}` for empty, default escaping, "R" floats with `.0`); `Preferences`
  (`new`, `path`, `data`, `load`, `save(can_create_file)`, `clear`, `put` with `auto_save`, `contains`, `value`,
  `get_i32`, `get_f32`, `get_bool`, `get_string`, `get_all_keys`).
- `rust/crates/trs_input/src/profile.rs` (new, 837 lines): `ButtonControlMode(i64)` with the four values (kept as the
  number read); `PlayerInputProfile` with the four key tables (`mode`, `mode_mut`, Keyboard, KeyboardUI, XBoxGamepad,
  XBoxGamepadUI in C# order), `new` (vanilla's field initialisers), `initialize(style, reset)`, `load(dict, originals)`,
  `save()`, `conditional_add_profile`, `conditional_add`, the five copy functions, `using_dpad_hotbar`,
  `using_dpad_movekeys`, `show_name`, `hotbar_allows_radial`; `bindings_from_value` and `bindings_to_value`.
- `rust/crates/trs_input/src/triggers.rs`: `OrderedMap::remove` (5 lines; `Dictionary.Remove`, the order of the others kept).
- `rust/crates/trs_input/src/lib.rs`: the two modules and the doc lines.
- `rust/crates/trs_input/fixtures/input_profiles_synthetic.json` (26,414 bytes): five profiles keyed `Preset Alpha` to
  `Preset Echo`, `Selected Profile` = `Preset Charlie`; the key names are the real file's trigger names (in the trigger
  table's order), the binding values are made up from the Keys and Buttons tables, the settings are made up. No personal data.
- `rust/crates/trs_input/fixtures/input_profile_synthetic.json` (4,662 bytes): the `Preset Charlie` profile alone, at the
  top level of its own file.
  Both were written by a small Python script in the session scratchpad (`json.dumps(indent=2, ensure_ascii=False)`), not
  checked in as a generator; they are fixtures, not generated code.

**Tests and checks run**
- `cargo build --release --workspace` (from `rust/`): Finished; no warning from `trs_input` (one pre-existing warning in
  `trs_present`, not touched).
- `timeout 100 cargo test --release --lib -p trs_input`: 78 passed, 0 failed (49 before 9a3a; 29 new: 12 in
  `preferences`, 17 in `profile`).
- Preferences: the fixture round-trips byte for byte (`read_json` then `write_json`); the fixture keeps every key and
  the order (top level, the profile keys, the first three binding names of Mouse And Keyboard); number kinds and their text
  (`0.0`, `123.0`, `-0.0`, `0.3` as single, `0.0001`, `1E-05`, `1.5E-07`, `1E+15`, `1.25E+20`); string escaping; empty
  containers and layout; malformed text rejected; a repeated name; `Load`/`Save` round trip of the fixture in a temp folder;
  `Load` failures (missing file, bad JSON, a top-level array, `null`) return false and keep the data; `Put` with AutoSave
  writes the exact text; typed `Get` conversions and defaults; `Convert.ToInt32` rounding and range.
- **The real file (copy only).** `copy_of_the_real_input_profiles_round_trips`: copies `~/.local/share/Terraria/input profiles.json`
  to a temp folder, loads and saves the copy, and compares the bytes: EQUAL (it ran; it skips when the file is absent).
  `real_profiles_load_then_save_to_the_same_text`: every profile of the copy loads into `PlayerInputProfile` and saves to
  the same text (EQUAL). The original file was only read (mtime unchanged).
- Profile: the fixture profile loads, then saves to the input file's exact bytes; every bound key is kept in order;
  `initialize` visits the four modes in order with 60 triggers each; the defaults; the hotbar off value -1; a settings
  error names its entry and keeps the entries before it; the migrations for an old file (copies from the original, the
  KeyboardUI `Mouse1` addition) and their absence at version 326; the missing original is an error; `ConditionalAddProfile`
  removes the lists the original also has, keeps a list whose length differs, drops a same-length list whatever its names
  (vanilla's comparison, kept), fails when a longer list matches the original's prefix (C# throws), and does not add an
  empty dict; `ConditionalAdd` in its three cases; the three gameplay/hotbar/map copies and the gamepad copies (both gamepad
  modes); the advanced copy; the copy into a profile without the key panics (C# throws); `UsingDpadHotbar` and
  `UsingDpadMovekeys` (every button, the fourth UI button, one wrong gamepad button); the four D-pad names are XNA names.

**Not run**
- No probe, no oracle, no vanilla dump, no hash, no game. The Newtonsoft formatting rules above are checked against the
  user's real file (byte-equal), not against a live Newtonsoft run (no Mono or .NET run here, and none allowed in this
  sub-step). The real file has no exponent floats, no escapes and no empty containers, so those rules are checked only by
  the unit tests written from Newtonsoft's documented defaults.
- `PlayerInput.Save` and `PlayerInput.Load` (the file's `Selected Profile` and the profile dictionary): 9a3b.

**Caller inputs and outputs**
- `Preferences::new(path)`, `load() -> bool`, `save(can_create_file) -> bool`; `put`, `get_*`, `data()`.
- `PlayerInputProfile::new(name)`; `initialize(style, &mut reset)` where `reset` is `PlayerInput.Reset` (9a3b);
  `load(&OrderedMap<Value>, &originals) -> Result<(), ProfileError>`; `save() -> OrderedMap<Value>`;
  `originals` is `OrderedMap<PlayerInputProfile>` standing for `PlayerInput.OriginalProfiles` (9a3b fills it).
- `conditional_add_profile(dicttouse, k, mode, &mut dict, &originals) -> Result<(), ProfileError>` (the dict is mutated, as in C#).
- Outputs for the file writer: `write_object(&OrderedMap<Value>) -> String`.

**Client-kept structs:** none (the profile is settings state read from and written to `input profiles.json`; no snapshot).

**Gaps and open questions**
1. Not ported from `Preferences`: the `OnLoad`, `OnSave` and `OnProcessText` events (no caller in the input layer uses
   them; `Main` may use `OnProcessText` for `config.json`, to check at 9f2 or in the config port), BSON (`useBson`) and
   `parseAllTypes`.
2. `Get<T>` for a `JObject` (a nested object read as a class) returns the default; no vanilla caller in this sub-step
   needs it. `Get<string>` converts only from a string (vanilla also prints numbers and `True`/`False`).
3. The reader is strict JSON. Newtonsoft also accepts comments and trailing commas; vanilla's writer never writes them.
   A lone surrogate escape reads as U+FFFD. A repeated name in Newtonsoft's object reader may not keep the first position;
   not checked (no run).
4. `NaN` and `Infinity` are written as bare tokens (Newtonsoft's behaviour), which is not JSON; no value produces them.
5. C# `CopyKeysFrom(profile, ...)` with the same object as source would empty the list (Clear, then AddRange of itself).
   Rust borrows make that call impossible here; no caller copies a profile into itself.
6. `CopyGamepadSettingsFrom` and the two advanced/gamepad copies ignore their `mode` argument, as vanilla does.
7. `Load` applies entries one at a time and returns the first error (as C#'s exception leaves the earlier entries applied).
8. `ConditionalAddProfile` returns `Err` where C# throws (`ArgumentOutOfRangeException`); the caller decides what to do.
9. Rust `Preferences` is not thread-safe by design (vanilla's `lock` is not needed: one owner).

**Vanilla differences:** none intended in the data. The reader is stricter than Newtonsoft (gap 3); nothing vanilla
writes is rejected.

**Handoff to 9a3b (`PlayerInput.cs` 716-871, 2039-2068, `Reset` 2069-2524 via `tools/gen-input-presets.py`, the T4 probe):**
- Build `PlayerInput`'s `OriginalProfiles` as `OrderedMap<PlayerInputProfile>` (keyed by name, insertion order as the C#
  Dictionary), and pass `&reset` into `PlayerInputProfile::initialize`. The migrations need `"Redigit's Pick"` (`MIGRATION_SOURCE`) in it.
- `PlayerInput.Load` and `Save` use `Preferences` (`InputProfiles`, the file `input profiles.json`, D13) and this profile
  type; the `Selected Profile` string is the caller's own key.
- The presets (`Reset`) must call `KeyConfiguration::process`-equivalent setters (the `key_status` accessors); `Reset`
  is generated by `tools/gen-input-presets.py` with a `--check` mode (9a3b).

## 9a3b status (2026-12-17)

Code commit 2cfde1a (explicit paths). This status: a second commit. Scope as the split table's row 9a3b:
`PlayerInput.cs` 716-871 (`SetSelectedProfile`, `Initialize`, `Hook_OnEnterWorld`, `Save`, `Load`, `ManageVersion_1_3`,
`LockGamepadButtons`, `IsGamepadButtonLockedFromUse`), 2039-2068 (the pretty print), `Reset` 2069-2524 (generated). No vanilla
change, no snapshot, no input bit, no CALL op, no new dependency. The FNA source was not needed and was not read.

**Files**
- `tools/gen-input-presets.py` (new): writes and checks `presets_gen.rs`. Reads `PlayerInput.cs` 2069-2524 (`Reset`) and
  229-237 (`KnownTriggers`), and the FNA `Keys.cs` and `Buttons.cs` names (reuses `parse_enum_body` of
  `tools/gen-input-tables.py`). It accepts only the statement shapes `Reset` has today and stops on anything else. Checks: the
  four presets and five modes are all present, every trigger is in `KnownTriggers`, every `Buttons.X` and `Keys.X` name exists,
  the Add count equals the rows. `--check` prints `up to date`.
- `rust/crates/trs_input/src/presets_gen.rs` (generated): `PRESET_BINDINGS` (389 rows, the 389 C# `Add` calls in C# order) and
  `reset(c, style, mode)`, the port of `PlayerInput.Reset` (appends to each trigger's list; `None` and `Mouse` change nothing).
- `rust/crates/trs_input/src/player_input_profiles.rs` (new): `InputProfiles` (the explicit state of the `PlayerInput` statics):
  `file: Preferences` (= `Main.InputProfiles`), `profiles` and `original_profiles` (`OrderedMap<PlayerInputProfile>`),
  the selection and the current profile (by name), `buttons_locked`, `triggers: TriggersPack`. Functions: `initialize(dir)`,
  `set_selected_profile`, `selected_profile`, `current_profile(_mut)`, `save()`, `load()`, `manage_version_1_3(&Preferences)`,
  `lock_gamepad_buttons(trigger, mode)`, `is_gamepad_button_locked_from_use`, `buttons_locked`/`set_buttons_locked`; free
  functions `on_enter_world`, `pretty_print_profiles`, `pretty_print_profiles_old`, `reset`. Constants `PROFILE_FILE_NAME`
  (`input profiles.json`), `SELECTED_PROFILE_KEY`, `CUSTOM_PROFILE`, `VERSION_1_3_MIGRATION` (20 pairs), `PRESET_PROFILES`.
- `rust/crates/trs_input/src/preferences.rs` (edited): new field `on_process_text: Option<fn(&mut String) -> Result<(), String>>`
  (vanilla's `OnProcessText` event). `save` applies it to the written text; an error stops the save and returns false, as the C#
  `catch` does. `Preferences::new` sets it to `None`, so 9a3a's behaviour is unchanged (its tests stay green).
- `rust/crates/trs_input/src/profile.rs` (edited): `try_mode(mode) -> Option<&KeyConfiguration>` (`TryGetValue`; `mode()` panics on
  `Mouse`, which the lock rule must not do).
- `rust/crates/trs_input/src/lib.rs` (edited): the two module lines and the doc lines.
- `csharp/spike/headless/InputProfileProbe.cs` (new, not compiled): the T4 probe. Runs `Initialize` on a scratch save folder, prints
  `SELECTED`, `PROFILE`, `ORIGINAL` and `BINDING` lines (profile, mode int, trigger, names). With `INPUT_PROFILE` (a COPY) and
  `INPUT_PROFILE_OUT` it runs `Load`, prints the loaded `BINDING` lines and `LOADED`, runs `Save` and copies the saved file out.
- `tools/build-input-profile-probe.sh` (new, copy of `build-input-probe.sh` with the T4 entry point; `bash -n` passes; not run).

**Decisions taken inside the sub-step (no user answer needed; please check)**
- `initialize(dir)` sets the file to `dir/input profiles.json`; `load()` and `save()` take no path and use that file. The brief
  said `load(path)`/`save(path)`; one path for both is how vanilla's `Main.InputProfiles` works, so the path is set once.
- `Initialize` installs the pretty print as the file's `OnProcessText` (vanilla's `+=`). The pretty print is a no-op on LF; the
  Rust writer writes LF, which the user's real file already is (round trip is byte-equal).
- `ManageVersion_1_3` reads only string config values (`Get<string>`); a non-string value is skipped (see gap 2).
- `LockGamepadButtons` takes `current_input_mode` as an argument: `CurrentInputMode` is 9a4's state.
- `_buttonsLocked`, `_currentProfile` and `_selectedProfile` are fields of `InputProfiles` (snapshot component
  `PlayerInput._buttonsLocked`, PlayerInput.cs 595, is exposed by `buttons_locked`/`set_buttons_locked`; no snapshot code here).

**Tests and checks run**
- `python3 tools/gen-input-presets.py --check`: `up to date: 389 bindings in 20 (preset, mode) cases`.
- `cargo build --release --workspace` (from `rust/`): Finished; no warning from `trs_input` (the warnings shown are in
  `terraria_rs` and `trs_client`, not touched).
- `timeout 100 cargo test --release --lib -p trs_input`: 104 passed, 0 failed (78 before 9a3b; 26 new). New tests:
  - `initialize`: five profiles then four originals in order, `Custom` selected and on the Redigit preset, the 60 triggers set up,
    the file in the given folder, a second `initialize` panics (`Dictionary.Add`).
  - presets: `redigit_keyboard_and_ui_bindings_from_the_csharp` (17 bindings), and `spot_checks_25_bindings_per_preset_equal_the_csharp`
    (25 rows over the four presets and the four modes; each expected value read from the C# `Reset` lines, see the check below).
  - `generated_table_equals_the_csharp_reset`: an independent Rust parse of `PlayerInput.cs` 2069-2524 equals all 389 rows (skipped
    without `pristine/`).
  - `reset_mouse_and_none_change_nothing`.
  - selection: unknown name ignored; `load` picks the saved name, else the first profile; missing selection gives the first profile;
    the empty entries and non-object entries are skipped; a file with no valid profile changes nothing; a missing file changes nothing.
  - `save` then `load` restores profiles and the selection; `save` writes `Selected Profile` then the profiles in order, LF; no
    selection writes `null`.
  - migration: `manage_version_1_3` copies the 20 pairs into `Custom`'s Keyboard and KeyboardUI (KeyboardUI `Up` keeps `W`,`Up`),
    skips a non-string value, leaves the gamepad tables and the other profiles alone; missing `Custom` is an error; the table is
    the 20 C# pairs.
  - locks: the Keyboard-free gamepad rule (`Jump` on Redigit's gamepad is `LeftTrigger`), `Mouse` adds nothing, an empty list adds
    nothing, duplicates accumulate in order, a set clears; no current profile adds nothing.
  - `on_enter_world` for the local player only.
  - pretty print: LF text unchanged by both functions; CRLF `  "A": {` worked by hand from the C# steps gives `  "A": \r\n  {`; CRLF
    short array joins; the no-quote error.
  - `copy_of_the_real_input_profiles_round_trips_byte_for_byte`: RUN (the file exists, so it was not skipped). A copy of the user's
    `input profiles.json` (`~/.local/share/Terraria`, read only) goes to a temp folder; `initialize`, `load`, `save`; the bytes are
    EQUAL to the copy.
- Spot checks: the 25 rows were checked against the C# lines before the test was run (a script printed the `Reset` lines for each
  row). Three rows I first wrote were wrong and were replaced with C# values (`Yoraiz0r` keyboard has no `Throw`; `Console (Xbox)`
  has no keyboard `Dash` or gamepad `Dash`), so the expected values come from the C#, not from memory.

**Not run**
- The T4 probe (`InputProfileProbe.cs`) is not compiled or run; `tools/build-input-profile-probe.sh` is not run. Its dump of
  `Profiles`/`OriginalProfiles` after `Initialize`, and the load-then-save result of vanilla, are not compared with the Rust side yet
  (the Rust side has the structures and the byte-equal round trip, not the dump lines). The comparison waits for the user's go.
- No oracle, no game, no hash. The Newtonsoft output is checked against the user's file (byte-equal), not against a live run.

**Caller inputs and outputs**
- `InputProfiles::new()`, then `initialize(dir)` (the folder of `input profiles.json`; the game passes `Main.SavePath`; tests a temp folder).
- `load()` (void; a missing file or no valid profile changes nothing), `save() -> bool`.
- `manage_version_1_3(&Preferences) -> Result<(), String>` (the caller is the `config.json` load path, step 9f2 or the config port).
- `lock_gamepad_buttons(&str, InputMode)` (the caller passes `CurrentInputMode`), `is_gamepad_button_locked_from_use(&str) -> bool`.
- `reset` for `PlayerInputProfile::initialize`: `&mut presets_gen::reset` (the 9a3a signature takes `&mut dyn FnMut`).

**Client-kept structs:** `InputProfiles` is the client-kept state of the profiles; it is not in the snapshot except `_buttonsLocked`
(a snapshot component in vanilla; the snapshot code is not written here).

**Vanilla differences:** none intended. The data equals the C# `Reset` by the generator and by the independent parse; the file
round trip is byte-equal on the user's file.

**Gaps and open questions**
1. `Hook_OnEnterWorld` is a function; the subscription to `Player.Hooks.OnEnterWorld` belongs to step 10 (the sim's player events).
   `Main.SmartCursorWanted_GamePad` is passed in as `&mut bool`.
2. `Get<string>` in `ManageVersion_1_3` and `Load`: only a JSON string is read (9a3a gap 2). Vanilla would also print a number or
   `True`/`False` into the string; the migration keeps the non-string skip. No caller in the file has such a value.
3. `LockGamepadButtons` with no current profile does nothing; C# throws a NullReferenceException. Not reachable after `Initialize`.
4. `Load` ignores the file's read result, as vanilla does (`Main.InputProfiles.Load()` return value is not used).
5. `CurrentInputMode` is an argument (9a4 owns the mode state); `PlayerInput.Triggers` is `InputProfiles.triggers`.
6. The pretty print is ported and tested on LF (no-op) and on hand-worked CRLF cases; it is not compared with a vanilla CRLF
   output (no Windows run). The Rust writer is LF only. Whether vanilla on Linux writes LF was not checked by a run (the user's
   file is LF).

**Handoff to 9a4 and later**
- `InputProfiles` is the single owner of the profile state. For 9a4: `current_profile()` gives the `KeyConfiguration` by mode
  (`try_mode`/`mode`), and the locks take the current mode as an argument.
- For 9f2 (close-out): `initialize(dir)` with `Main.SavePath`, `load`, `manage_version_1_3` after the config load (when vanilla
  does it), `save` on the same triggers vanilla saves on; the `Hook_OnEnterWorld` subscription is step 10.
- The T4 probe: on the user's go, build with `tools/build-input-profile-probe.sh`, run it on a scratch folder with a COPY of
  the user's `input profiles.json` (`INPUT_PROFILE`, `INPUT_PROFILE_OUT`), and diff the `BINDING`/`ORIGINAL` lines against the
  Rust tables (the same fields as `presets_gen::PRESET_BINDINGS`, one line per trigger).

## 9a4a status (2026-12-17)

Code commit 8ffd6f7 (explicit paths). This status: a second commit. Scope as the split table's row 9a4a: `PlayerInput.cs`
20-228 (`SettingsForUI`, `FastUseItemMemory`, `MiscSettingsTEMP`, `RawMouseScale`, the statics), 238-552 (the statics, the
mode setter, `UsingGamepad`, `IgnoreMouseInterface`, `InvisibleGamepadInMenus`, `CursorIsBusy`, the housing properties,
`ListenFor`, `InvalidateKeyboardSwap`, `ResetInputsOnActiveStateChange`, `GetPressedKeys`), 638-715 (fast use and building
mode), and `TriggersSet.cs` 927-945 (`ShouldLockTileUsage`, `IsInputFromGamepad`). No vanilla change, no snapshot, no input
bit, no CALL op, no command kind, no new dependency. The FNA source was not read (not needed here).

**Files**
- `rust/crates/trs_input/src/input_state.rs` (new): `InputState` (the statics, in C# order), `InputEnv` (the caller struct,
  with the out-queue `effects`), `InputEffect` (the side effects, in order), `ItemFacts` (`IsAir`), `LocalPlayerFacts`,
  `MouseState`, `FastUseItemMemory`, `get_pressed_keys`, `concat_pressed_keys`, `is_input_from_gamepad`, and the rules
  (mode setter, `using_gamepad(_ui)`, `ignore_mouse_interface`, `cursor_is_busy`, `controller_housing_cursor_active`,
  `invisible_gamepad_in_menus`, housing position, screen sizes, `listen_for`, `invalidate_keyboard_swap`,
  `reset_inputs_on_active_state_change`, `enter/exit/verify_building_mode`, `try_reverting_to_mouse_mode`,
  `should_lock_tile_usage`).
- `rust/crates/trs_input/src/settings_for_ui.rs` (new): `SettingsForUI` (`current_cursor_mode`,
  `frames_since_last_time_in_mouse_mode`) and its rules: `show_gamepad_hints`, `allow_secondary_gamepad_aim`,
  `push_equipment_area_up`, `show_gamepad_cursor`, `highlight_things_for_mouse`, `prevent_highlights_for_gamepad`,
  `set_cursor_mode`, `update_counters` (wrapping add, as unchecked C#).
- `rust/crates/trs_input/src/replay.rs` (edited): `format_mode_fields(mode, cursor, writing)` gives the probe's tail
  ` mode=<n> cursor=<n> writing=<0|1>` (`InputProbe.cs` 160-162) with a test. The values are not produced yet (see below).
- `rust/crates/trs_input/src/lib.rs` (edited): the two module lines and the doc lines.

**Design (the one thing to read first)**
- No globals. `InputState` holds the statics. `TriggersPack` is not owned by `InputState` (it is `InputProfiles::triggers`,
  9a3b); the methods that reset or set `Triggers.Current` take `&mut TriggersPack`.
- Values from `Main`, `Main.player[Main.myPlayer]`, `ItemSlot`, `FocusHelper`, `DebugOptions` and the navigator come in as
  `InputEnv`, read at call time. Fields and the C# line that reads each (PlayerInput.cs unless noted):
  `force_gamepad` (DebugOptions.ForceGamepad, Testing/DebugOptions.cs 42; read at 105, 380, 1408);
  `game_menu` (355); `ingame_options_window` (355); `player_inventory` (355); `in_game_ui_has_state` (`Main.InGameUI.CurrentState != null`, 355);
  `invisible_cursor_for_gamepad` (`Main.InvisibleCursorForGamepad`, Main.cs 282; 355); `game_paused` (`Main.gamePaused`, 409);
  `show_frame_rate` (Main.cs 1068; 61); `gamepad_disable_instructions_display` (Main.cs 286; 63); `ui_scale` (`Main.UIScale`, 432, 434);
  `ui_link_available` (`UILinkPointNavigator.Available`, UILinkPointNavigator.cs 115; 413);
  `ui_link_current_point` (`UILinkPointNavigator.CurrentPoint`, UILinkPointNavigator.cs 113; 454, 456);
  `circular_radial_opacity`, `quicks_radial_opacity` (`ItemSlot`, ItemSlot.cs 296, 298; 440);
  `allow_input_processing` (`FocusHelper.AllowInputProcessing`, FocusHelper.cs 111; 508);
  `local_player` (`UsingOrReusingItem` Player.cs 4052; `itemAnimation` 684; `talkNPC` 355, 1007; `sign` 355; `dead`; `Center`; `inventory`, `new Item[59]` Player.cs 1559);
  `mouse_item` (`Main.mouseItem`; 188-701);
  `keyboard_device` (`Keyboard.GetState()` at 513-515);
  `key_state` (`Main.keyState`, read by `GetPressedKeys`, written at 513);
  `input_text`, `old_input_text` (`Main.inputText`, `Main.oldInputText`, written at 514-515); `key_count` (`Main.keyCount`, written at 516).
- Side effects are queued in `InputEnv::effects` in the C# order and applied by the caller to its real objects:
  `BindingChange` (`OnBindingChange`, 383-385; the event subscriber is `ItemTooltip.InvalidateTooltips`, Main.cs 10765, and
  a caller with no subscriber ignores it, as `!= null` does); `PlaySound(10)` (EnterBuildingMode, 659) and `PlaySound(11)` (ExitBuildingMode, 676); `PickupItemIntoMouse{slot}` (`ItemSlot.PickupItemIntoMouse`, ItemSlot.cs
  1695, the caller runs vanilla's function); `SwapMouseItemWithSlot{slot}` (`Utils.Swap` of `Main.mouseItem` and an inventory
  slot, 684, 689, 701, 667, 662); `SetLocalMouseInterface(true)` (681); `NavigatorChangePoint(point)` (`UILinkPointNavigator.ChangePoint`,
  676 region); `NavigatorUnCachePosition` (`NavigatorUnCachePosition()`, called from `TryRevertingToMouseMode`, 9a4b).
- The item facts in `InputEnv` are not updated by the effects: the caller applies the effects, then refreshes `InputEnv`
  before the next call. The C# `FastUseItemMemory` keeps a `Player` reference; the only caller passes `Main.LocalPlayer`, so
  the port reads the local player at call time (`_player` is not stored).
- `TryRevertingToMouseMode` is in C#'s nested `SettingsForUI` class (PlayerInput.cs 96-103); it lives on `InputState` because it
  sets the mode and the triggers.

**Folded (Steam Deck, decision D3: `UseSteamDeckIfPossible` stays false, the Deck branches are not ported)**
- `ShowGamepadHints` (PlayerInput.cs 42-50) = `UsingGamepad`.
- `AllowSecondaryGamepadAim` (52-60) = always true (both arms are true with the Deck false).
- `PushEquipmentAreaUp` (62-72): the `&& !SteamDeckIsUsed` term is true and dropped.
- `ShowGamepadCursor` (84-95): the housing test, then `UsingGamepad` (the Deck arm dropped).
- `IgnoreMouseInterface` (404-420): the Deck arm (`SteamDeckIsUsed && cursor == Mouse && !mouseRight` returns false) dropped.
- `SteamDeckIsUsed` (422) is not ported (no field; D3).

**Tests and checks run**
- `cargo build --release --workspace` (from `rust/`): exit 0; no warning from `trs_input`.
- `timeout 100 cargo test --release --lib -p trs_input`: 145 passed, 0 failed (104 before 9a4a; 41 new: `input_state` 31,
  `settings_for_ui` 9, `replay` mode tail 1). Tests in `input_state.rs`:
  - mode setter, every transition of the five `InputMode` values (25 pairs) without `ForceGamepad`, and with it (25 pairs,
    the blocked case keeps the gamepad mode); the `BindingChange` effect is queued exactly when `UsingGamepad` changes;
    two changes in sequence queue two events; the truth tables of `UsingGamepad` and `UsingGamepadUI`.
  - `ignore_mouse_interface`, `cursor_is_busy`, the housing range 600-649, `invisible_gamepad_in_menus` (menu open, radial
    busy, building mode, the option off, the housing point).
  - `ListenFor` and the capture flags (the mode is stored even with no trigger).
  - `GetPressedKeys`: `None`, `Kanji`, and every key 240-253 dropped (checked over all `Keys`); the invalidator string format.
  - `ResetInputsOnActiveStateChange`: the keys copied to `keyState`, `inputText`, `oldInputText`; `keyCount` 0; the two
    `Triggers.Reset()` calls (a single reset would leave `Old` set, so the test pins the second call); the record taken from
    the new `keyState`; no change when the activity state is unchanged.
  - `InvalidateKeyboardSwap` (match keeps the record, a change clears it).
  - `FastUseItemMemory`: inventory slot start, range 0-49 and 50, busy player, mouse-item path, `EndFastUse` swap only into
    an empty slot, `Item.IsAir`.
  - building mode: enter (sound 10, the point item taken when the mouse hand is empty, not when held, not when busy); exit
    (sound 11 unless quiet, `SetLocalMouseInterface` on a gamepad, `NavigatorChangePoint`, the swap-back rule with
    `itemAnimation`); verify (mouse empty, dead, neither).
  - `try_reverting_to_mouse_mode` (counter > 0 does nothing; 0 reverts and clears `UsedMovementKey`; under `ForceGamepad` the
    mode stays); `should_lock_tile_usage`; `is_input_from_gamepad` over five modes; housing position and UI screen sizes.
  - `settings_for_ui.rs`: the defaults, `push_equipment_area_up` table (6 cases), `show_gamepad_cursor` table, the highlights,
    `set_cursor_mode` under force, the counter reset rules, `update_counters` (mouse no count, wrap).
- Each test expectation was written from the C# statement (not from the code), and two were corrected by re-deriving the C#
  by hand before the first run (`InvisibleGamepadInMenus` is true while a menu is open).

**Not run**
- The T1 probe and the comparison of script 3: not run (no probe, no oracle, no vanilla dump, as the brief says). Script 3
  cannot produce the mode fields in the Rust harness yet: `mode`, `cursor` and `writing` are set by `UpdateInput` (9a4b),
  which this sub-step does not port. `format_mode_fields` only fixes the spelling. So the comparison of script 3's mode
  fields waits for 9a4b, not for 9a4a. The raw part of the Rust dump is unchanged.
- The `InputProbe.cs` build: not built (no probe runs in this sub-step).

**Not in this sub-step (owned by a later one)**
- `UpdateInput`, `MouseInput`, `KeyboardInput`, the mouse and wheel fields (`MouseX/Y`, `ScrollWheel*`, `MouseInfo`'s per-tick
  update), `RawMouseScale`, the zoom and cache code, `PostInput` (9a4b). `OnActionableInput` (908-910) and the rebinding lock
  fields (`NavigatorRebindingLock`, `_canReleaseRebindingLock`, `_memoOfLastPoint`, `BlockedKey`; read at 885-895 and 1600-1691)
  are not ported: 885-895 is 9a4b, and 1600-1691 is outside the 9a4a ranges. The capture flags are ported.
- `HousingScreenPosition` (`ToScreenPosition`, Utils.cs 1130: needs `Main.screenPosition`, `GameViewMatrix`, `UIScale`): a later
  stop with the view matrix. `HousingWorldPosition` is ported.
- The `StateSnapshot` registrations (553-635, `AddInputSnapshotComponents`): not ported (the snapshot is not changed here).
- `TriggersSet.CopyInto` and `CopyIntoDuringChat` (782-927): 9f1, as 9a1 said.

**Vanilla differences:** none intended. The Steam Deck branches are folded to their 1.0 value (D3, the user's decision).

**Gaps and open questions**
1. The side-effect queue (`InputEnv::effects`) is a design choice: vanilla calls sound, item and navigator functions in place.
   Please check that the caller pattern (drain after each call, refresh the env before the next) suits 10a; the alternative is
   passing each host as a trait. Not decided by the plan; I took the queue.
2. `OnBindingChange` is queued whenever `UsingGamepad` changes; the subscriber check is the caller's. Equal to vanilla's `!= null`.
3. Probe mode values (T1 script 3) come with 9a4b (gap in the probe format above).
4. `PlaySound(10)` and `PlaySound(11)`: the ids are vanilla's literal arguments; the sound engine (step 8h) decides what plays.

**Client-kept structs:** `InputState` and `InputEnv` are client-kept, per-tick input state. Not in the snapshot (the snapshot
registrations are not ported here). `InputProfiles` (9a3b) stays the owner of `TriggersPack`.

**Handoff to 9a4b**
- `InputState` has the fields `UpdateInput` writes for the mode: `input_mode`, `settings` (via `update_counters` and `set_cursor_mode`),
  `in_building_mode`, `writing_text`, `mouse_info` and `mouse_info_old`, `original_screen_width/height`, `housing_mouse_offset`.
  Add the rest of the statics it touches (`MouseX/Y`, `ScrollWheel*`, `RawMouseScale`, the cache fields, `OnActionableInput`,
  the rebinding lock fields) in 9a4b, in C# order.
- The caller of `UpdateInput` must call `InputState::try_reverting_to_mouse_mode` and `reset_inputs_on_active_state_change` with
  the same `InputEnv`, then drain `effects`.
- `format_mode_fields` is ready; 9a4b writes the `mode`, `cursor` and `writing` values into the Rust dump from `InputState`.

## 9a4b status (2026-12-17)

Code commit e9a1edd (explicit paths). This status: a second commit. Scope as the split table's row 9a4b: `PlayerInput.cs`
872-975 (`UpdateInput`, `UpdateMainMouse`, `CacheZoomableValues`, `UpdateHousingCursor`), 1395-1545 (`MouseInput`, `KeyboardInput`
with the blockKey and Alt+Tab rules), 1694-1717 (`PostInput`), 2015-2038 (navigator and lock-on cache and uncache), 2525-2576
(`SetZoom_*`); `RawInput` (the caller struct). No vanilla change, no snapshot, no new input bit, no CALL op, no command kind, no
new dependency. The FNA source was not read (not needed here).

**Files**
- `rust/crates/trs_input/src/raw_input.rs` (new): `RawInput { keys, mouse, gamepad }`, `RawGamePad` (connected, buttons as the
  XNA bit values, sticks, triggers; kept default, 9a5 reads it).
- `rust/crates/trs_input/src/input_update.rs` (new): `InputState::run_input_tick` (the whole per-tick path, see Design),
  `update_input`, `mouse_input`, `keyboard_input`, `post_input`, `check_rebinding_process_keyboard` (the non-capture branch),
  `game_pad_input` (9a5 stub, see Gaps), `update_main_mouse`, the caches (`cache_zoomable_values`,
  `cache_mouse_position_for_zoom`, navigator and lock-on cache/uncache), `set_zoom_ui/background/world/unscaled/mouse_in_world`,
  `screen_to_world_position`, `update_housing_cursor`, `transform_point2` (XNA's `Vector2.Transform`), `MOUSE_KEY_NAMES`. 19 tests.
- `rust/crates/trs_input/src/input_state.rs` (edited): `InputEffect` gains `ForceMoveTo(i32)` and `ActionableInput`; the
  `NavigatorUnCachePosition` effect is gone (it is a direct call now, `navigator_uncache_position`, as the C# function is on
  `PlayerInput`); `ViewValues` and `Mat4` (XNA layout); `InputEnv` gains `old_key_state`, `block_key`, the Main mouse and screen
  values, `gamepad_cursor_alpha`, `smart_cursor_is_used`, `view`; `InputState` gains the mouse, wheel, cache, thumbstick,
  `mouse_keys`, `raw_mouse_scale`, the rebinding-lock fields and `grapple_and_interact_are_shared`.
- `rust/crates/trs_input/src/replay.rs` (edited): the dump now has the vanilla tail (`VanillaTail`, `format_vanilla_tail`:
  ` mode= cursor= writing= pmouse= pscroll= psticks= cur= old= jp= jr=`, the probe's order, `InputProbe.cs` 160-168),
  `trigger_bits` (60 characters in `KNOWN_TRIGGERS` order), `raw_input_for_tick`, `run_script` (the game's path, with the
  profile of `PlayerInput.Initialize`: `Custom`, the Redigit preset), and an ignored test `write_rust_dumps`.
- `rust/crates/trs_input/src/lib.rs` (edited): the two module lines and the doc lines.
- `csharp/spike/headless/InputProbe.cs` (edited, not built): the tick order is fixed (see Design). Not compiled, not run.

**Design (read first)**
- Keyboard lag, as vanilla: `Main.DoUpdate_HandleInput` (Main.cs 18572-18584) calls `UpdateInput` first, and only then sets
  `oldKeyState = keyState` and `keyState = Keyboard.GetState()` (or default while unfocused). So the keys read at tick N are
  processed at tick N+1. `run_input_tick` does the two halves in that order and applies the focus rule to the read.
- Mouse is not lagged: `MouseInput` reads it inside `UpdateInput` of the same tick.
- Caller pattern (for 9b2 and the replay): fill `RawInput` from the device, set `env.allow_input_processing` (FocusHelper),
  set `env.main_*` and `env.view` from `Main`, call `run_input_tick`, apply `env.effects` in order, then copy `env.main_*`
  back to `Main`. The replay ignores the effects (it has no game objects).
- `CheckRebindingProcessKeyboard` returns early with `NavigatorRebindingLock > 0` when no rebinding is in progress. The capture
  branch is `unimplemented!` on purpose: nothing can start a rebinding before 9d1, and a silent wrong answer would be worse.
- Steam: `SocialAPI.Mode == Steam` is never true (no Steam), so the Tab rule is `Tab && Alt`. Steam Deck: not used (D3).

**Tests and checks run**
- `cargo build --release --workspace` (from `rust/`): Finished; no warning from `trs_input`.
- `timeout 100 cargo test --release --lib -p trs_input`: 168 passed, 0 failed, 1 ignored (`write_rust_dumps`). The 9a4a count
  was 145; 9a4b adds 23 (19 in `input_update`, 4 in `replay::run_tests`), and the 9a4a `NavigatorUnCachePosition` test was
  changed to the direct call.
- Replay tests (`replay::run_tests`). Each expected line is written from the C# by hand, and the trigger bits are written as the
  `KnownTriggers` indices of PlayerInput.cs 206-212 (a test pins `KNOWN_TRIGGERS` to that list):
  - Script 1, ticks 2-4 (keyboard, focus loss). Tick 2: A is processed (Processkey, Left = 4, `flag4` sets Keyboard). Tick 3
    (focus 0): the read of tick 2 (A, D) is processed, A is held so CopyKeyState keeps Left, D is new so Right (5) is set; the raw
    part shows `keys=-` because focus 0 does not read. Tick 4: nothing processed, Left and Right are JustReleased.
  - Script 2, ticks 3-5 (mouse, wheel). Tick 3: the wheel goes 0 to 120, `pscroll=120`, mode Mouse (2), MouseLeft released.
    Tick 4: Right button, Processkey(Mouse2) = MouseRight (1), `pscroll=0`, flag4 sets Keyboard. Tick 5: Middle (Mouse3, unbound),
    `pscroll=-120`, MouseRight released.
  - Script 3, ticks 1-3 (mixed). Tick 1: LeftShift is read, nothing processed yet (mode 2). Tick 2: LeftShift processed,
    SmartSelect (10). Tick 3: the read of tick 2 (A, LeftShift) is processed; SmartSelect is copied (held), A sets Left (4),
    the left button sets MouseLeft (0). Tick 3's own row has no keys (`keys=-`).
  - `all_scripts_run_every_tick`, `unknown_key_name_is_an_error`, `trigger_bits_is_sixty_characters_in_known_order`.
- Unit tests (`input_update::tests`): the unfocused mouse branch (buttons released, raw wheel kept), buttons 1-5 order, raw
  mouse scale truncation, the grab prevention (MouseX still set, the flag clears), ForceGamepad early return, blockKey (kept
  while held, cleared when unmatched), Alt+Tab (Tab skipped only with Alt), writing text (keys cleared, mouse kept), the
  grapple flag and the rebinding lock (`ForceMoveTo`), `ActionableInput` queued when a key is processed, the gamepad cursor
  alpha clamp, the zoom caches and `SetZoom_*` (UI scale 2 gives 50,25 and 400,300; the world zoom 2 gives 450,350), the
  navigator and lock-on caches, the housing cursor (inactive resets; active clamps to the screen), `transform_point2`.
- `python3 tools/input-check.py` on Rust-produced dumps (scratch folder, `TRS_INPUT_DUMP_DIR`): script 1 against itself exits 0
  (190 values compared); script 1 against script 2 exits 1 at tick 0 `mouse`; one argument exits 2. These only test the comparer,
  not vanilla.

**Not run**
- The probe: `InputProbe.cs` not compiled, `tools/build-input-probe.sh` not run, no vanilla dump, no comparison of the three
  scripts against vanilla. The T1 comparison of ticks 2-4, 3-5 and 1-3 is the check owed at the 9f1 checkpoint.
- The C# build scripts: not run (this sub-step's probe change is C#, but the probe is not built by any listed check).

**Gaps and open questions**
1. `GamePadInput` (9a5) is a stub: it adds `GamepadScrollValue` to the wheel (line 979, the one line ported) and returns no pad
   input. Any connected pad is ignored until 9a5. The replay scripts have pad rows at ticks 5-6 of script 3; they are not asserted.
2. `BlockedKey` (read by the rebinding code) is not ported; it belongs to 9d1.
3. The rebinding capture branch of `CheckRebindingProcessKeyboard` (PlayerInput.cs 1652-1691) is `unimplemented!`, reached only
   once a rebinding is listening (9d1).
4. `HousingScreenPosition` (`ToScreenPosition`) is not ported (a later stop with the screen-to-view code). `UpdateHousingCursor`
   takes the inverse view matrix as a caller value (`ViewValues::game_view_transform_inverse`, XNA's `Matrix.Invert`, computed
   by the caller; not ported here).
5. The probe's tick order was wrong in 9a0a (the keyboard was read before `UpdateInput` and `oldKeyState` was never set, so the
   CopyKeyState path could never run and the keys were one tick early). Fixed in `InputProbe.cs` in this sub-step; the Rust side
   follows vanilla. The raw part of a tick without focus prints `keys=-`, which needs the same rule on the Rust side (done).
6. `Main.cs` 18584 is still not routed by `input-raw` (the 9a0a gap 1): the probe reads it itself through the shim.

**Vanilla differences:** none intended. Steam and the Deck are folded (D3). Chroma (`Main.ChromaPainter`) and `DebugKeys` are
no-ops, as in the source (`DebugKeys` is empty; chroma is not ported).

**Caller inputs and outputs**
- In: `PlayerInputProfile` (the profile's key tables and `HotbarAllowsRadial`), `TriggersPack`, `RawInput`, `InputEnv`.
- Out: `TriggersPack` (current, old, just pressed, just released), `InputState` (mouse, wheel, mode, cursor, counters), the
  `env.main_*` values, `env.block_key`, `env.old_key_state`, `env.gamepad_cursor_alpha`, and `env.effects`.

**Client-kept structs:** `InputState`, `InputEnv`, `RawInput`, `ViewValues`: per-tick input state, not in the snapshot (the snapshot
registrations are not ported). `FastUseItemMemory` and the rest as in 9a4a.

**Handoff to 9a5 (the gamepad path)**
- Replace `game_pad_input` with the full `GamePadInput` (976-1088): it adds `gamepad_scroll_value` (already) and then reads
  `raw.gamepad`. It must return the `num` bit and set `gamepad_thumbstick_left/right` and the trigger bits, which `PostInput`
  and `UpdateHousingCursor` read. The `RawGamePad` fields are the input; `connected` is the first-pad rule (`FocusHelper.
  AllowInputProcessingForGamepad` and `SettingBlockGamepadsEntirely` are the caller's values to add to `InputEnv`).
- The double dead zone (plan 71 "Answers after the FNA read") is applied in 9a5, not here.
- Replay: scripts 3 ticks 5-6 (pad rows) become assertable once 9a5 lands; add their expected lines then.

## 9a5 status (2026-12-17)

Code commit c24d7f6 (explicit paths). This status: a second commit. Scope as the split table's row 9a5: `PlayerInput.cs`
976-1394 (`GamePadInput`: first connected of four, input mode choice, the button loop and its lock, thumbstick directions,
deadzones, scroll from the right stick, triggers, cursor movement from the right stick, the smart select pointer values) and
1718-1784 (`HandleDpadSnap`). No vanilla change, no snapshot, no new input bit, no CALL op, no command kind, no new
dependency. The FNA source was read earlier (9a0b, `fna_facts.md`, revision ee5f78d); nothing new was read here.

**Files**
- `rust/crates/trs_input/src/gamepad.rs` (new): `LEFT_DEAD_ZONE` (7849/32768), `RIGHT_DEAD_ZONE` (8689/32768),
  `TRIGGER_THRESHOLD` (30/255), `DeadZoneMode` (None, IndependentAxes, Circular), `independent_axis`, `process_stick`,
  `process_trigger`, `stick_and_trigger_bits` (the constructor's bits from the processed values: the double dead zone),
  `gamepad_state`. 10 tests.
- `rust/crates/trs_input/src/raw_input.rs` (edited): `RawGamePad` is `GamepadState` (connected, buttons, two sticks, two
  triggers); `RawInput.gamepads: [GamepadState; 4]`; `first_connected` (PlayerInput.cs 981-991).
- `rust/crates/trs_input/src/input_update.rs` (edited): `game_pad_input` (the whole 976-1394 body), `handle_dpad_snap`,
  `check_rebinding_process_gamepad` (non-capture branch; capture branch `unimplemented!`, 9d1), helpers `normalize`,
  `clamp_int`, `gamepad_loop_buttons` (Buttons in ascending value order), `is_a_building_item`. `run_input_tick` and
  `update_input` take `buttons_locked: &mut Vec<String>` (`_buttonsLocked`, owned by `InputProfiles`). 12 gamepad tests.
- `rust/crates/trs_input/src/input_state.rs` (edited): `ItemFacts` gains the fields the gamepad rules read (default is
  `Item()`: createTile, createWall, tileWand -1); `LocalPlayerFacts` gains `selected_item`, `velocity`, `direction`, `height`
  (42), `grav_dir`, scope, click pan, yoyo, torch, block range, ruler, builder status, mount, tile range (5, 3);
  `ViewValues` gains `dpad_snap_matrix` and its inverse (ZoomMatrix * EffectMatrix, caller values); `InputEnv` gains
  `block_gamepads_entirely`, `allow_unfocused_input_on_gamepad` (`allow_input_processing_for_gamepad()`),
  `ingame_fancy_ui_can_cover`, `smart_cursor_wanted_gamepad`, `map_fullscreen`, `map_fullscreen_pos`, `map_fullscreen_scale`;
  `InputState` gains `gamepad_allow_scrolling`, `dpad_snap_cooldown`, `prevent_cursor_mode_swapping_to_gamepad`,
  `smart_select_size`, `smart_select_center`.
- `rust/crates/trs_input/src/replay.rs` (edited): the pad row becomes `GamepadState` (its sticks and triggers are the processed
  XNA values, and the stick and trigger bits come from `stick_and_trigger_bits`); `replay_env()` is the fixed game state of
  the scripts (800 x 600 screen, player at (400, 300), air item, gameplay); `run_script_with(ticks, locks, configure)`; the
  dump format is unchanged (no format change was needed: the 9a0a columns already have the pad).
- `tools/input-check/script4_sticks.tsv` (new): 12 ticks, stick sweep through the profile edges (left X 0.25, Y 0.4 from
  the Redigit profile; `-0.2501`, `0.4`, `0.401`, `-0.4`, `-0.401`, right stick, trigger 0.3 and 0.31).
- `tools/input-check/script5_pad.tsv` (new): 8 ticks, button presses (A held and locked, released, B, B+X, DPadUp held). Run
  twice by the tests: gameplay, and UI with `ui_link_available` set.

**Design (read first)**
- Pad values in the script are the processed values XNA gives after FNA's dead zones (the SDL glue, 9b3, applies FNA's shapes
  to the raw SDL axes; `gamepad.rs` has the shapes for it and for the tests). The constructor's bits are derived as FNA's
  `GamePadState` does; PlayerInput never reads the stick and trigger bits (they are in `GAMEPAD_LOOP_SKIP_MASK`), so the
  double dead zone matters only as the state the glue builds. PlayerInput's direction tests and trigger tests read the
  processed values against the profile's dead zones (vanilla).
- `GamePadInput` runs with the keyboard's current state (not lagged): a pad acts on the tick it is read.
- Caller values for the game state come through `InputEnv` and `LocalPlayerFacts`/`ItemFacts` (no item tables are ported
  here: `GamepadExtraRange`, `GamepadWholeScreenUseRange`, `Yoyo` are the caller's per-item facts).
- The smart select pointer (`SmartSelectGamepadPointer`, 9a7) is not ported: `GamePadInput` stores the values it passes
  (`UpdateSize`, `UpdateCenter`) in `InputState::smart_select_size` and `smart_select_center`.
- `Main.MouseScreen` (`HandleDpadSnap`) is the Main mouse (`env.main_mouse_*`), which `UpdateMainMouse` sets at the end of the
  previous tick.
- Buttons are looped in ascending value order (the order `Enum.GetValues` gives for an enum with unique values; this was not
  read from the runtime, it is the standard .NET order).

**Tests and checks run**
- `cargo build --release --workspace` (from `rust/`): Finished; `trs_input` has no warning (the remaining warnings are in
  `terraria_rs`, `trs_client`, `trs_present`, not touched).
- `timeout 100 cargo test --release --lib -p trs_input`: 193 passed, 0 failed, 1 ignored (`write_rust_dumps`; 168 at 9a4b,
  +25 new: 10 in `gamepad`, 12 in `input_update::gamepad_tests`, 3 in `replay::run_tests`).
- `cargo test ... -- --ignored write_rust_dumps` into a scratch folder: wrote `script4.rust.dump` (and 1-3).
  `python3 -I tools/input-check.py script4.rust.dump script4.rust.dump`: equal over 12 ticks, 228 values, exit 0 (this tests
  the comparer only, not vanilla).
- Hand-derived expectations (the asserted lines, each derived from the C# lines cited in the test comments):
  - script 4, ticks 1-3 (`script4_sticks_ticks_1_to_3`): tick 1 left X at the edge 0.25 gives no Right, but a non-zero left
    stick sets the mode to 3 (1085); tick 2 diagonal (-0.5, 0.5 raw) gives Left (4) and Up (2); tick 3 right stick 0.5 moves
    MouseX 400 to 404 and sets cursor mode 1 (1190-1205, 1333-1341).
  - script 5 gameplay, ticks 1, 3, 4, 6 (`script5_pad_gameplay_ticks_1_3_4_6`): A locked and held (no action, mode 2); B
    gives MouseRight (1) and Grapple (9) and mode 3; X adds LockOn (48); DPadUp moves the cursor to (408, 280) with cursor
    mode 1 (HandleDpadSnap, tile (25, 17)).
  - script 5 UI, ticks 3-5 (`script5_pad_ui_ticks_3_to_5`): B is Inventory (8) and switches to mode 4 with cursor mode 1;
    X adds Grapple (9); release clears.
  - The lock's release and the unit tests above cover the rest.
- Unit tests (not in the scripts): first connected of four (pad 0 wins; a disconnected slot is skipped), block entirely,
  unfocused pads read only with `AllowUnfocusedInputOnGamepad`, the button loop skip mask (bit 0x00200000 as a button does not
  press Left), the lock (held and locked: not processed; release removes the first occurrence only), profile X inversion,
  UI right-stick scroll (once per allowance, +8 for a raw stick up of 0.5), cursor reach clamp (478 to 480), the smart cursor
  reach step (400 to 480), d-pad snap (step, hold cooldown 5, release clears, next press steps to (408, 264)) and the
  navigator early return. The dead zone shapes (None, IndependentAxes, Circular) are tested at, just below and just above the
  edges; the double dead zone thresholds (left 0.4217, right 0.4600, trigger 0.2215) are tested by raw values just below and
  just above.

**Not run**
- The probe: `csharp/spike/headless/InputProbe.cs` is not changed and not built; no vanilla dump of script 4 or 5; no
  comparison. Owed at the 9f1 checkpoint, with the probe setting the replay's fixture: `Main.screenWidth` 800,
  `screenHeight` 600, `Main.screenPosition` (0, 0), the local player's `Center` (400, 300), `height` 42, an air selected
  item, `Main.SettingBlockGamepadsEntirely` false, `AllowUnfocusedInputOnGamepad` false; and for the UI run
  `UILinkPointNavigator.Available` true. The probe also needs the pad routed as a `GamePadState` built from the script's
  processed values (the FNA constructor's bits).
- The script 5 Rust dump was not written (the `write_rust_dumps` test covers scripts 1-4).
- No C# build (no C# changed).

**Gaps and open questions**
1. The trigger threshold (0.3 in the profile) is tested by the shape functions and not in a script line: script 4 ticks 10-11
   are not asserted.
2. `IngameFancyUI.CanCover()` has a side effect (it clears `CoverForOneUIFrame`); the port takes `ingame_fancy_ui_can_cover` as a
   value. The caller must evaluate it at most once per tick, when the earlier terms of vanilla's `||` chain are false, and do
   the one-frame clear. Plan 71 9b2/10a must wire this.
3. The rebinding capture branch (`CheckRebindingProcessGamepad` 1605-1641) is `unimplemented!` (9d1). Nothing can start a
   rebinding before 9d1, so it is not reached.
4. `BlockedKey` remains for 9d1 (as the brief says).
5. The map pan writes `map_fullscreen_pos` in the env; the caller copies it back to `Main.mapFullscreenPos`.
6. Item facts: `GamepadExtraRange`, `GamepadWholeScreenUseRange` and `Yoyo` are caller values (the item tables are in
   `terraria_rs`, not in this crate).

**Vanilla differences:** none intended. The pads are read as the processed XNA values (the FNA dead zones are the glue's, 9b3).

**Handoff to 9a6 and 9b3**
- 9a6 (instruction text, glyphs) reads `InputState` (`using_gamepad`, `input_mode`), the `GamepadThumbstick*` values and the
  `Triggers` (done). The stick and trigger bits are in `GamepadState::buttons` (9b3 sets them with `gamepad::gamepad_state`).
- 9b3 (SDL glue) builds `GamepadState` from the device: apply `gamepad::process_stick` / `process_trigger` with
  `DeadZoneMode::IndependentAxes` (FNA's default `GamePad.GetState` mode; measured by T2), then `gamepad::gamepad_state` for
  the bits, first-connected of four is `raw_input::first_connected`. The profile dead zones are applied by `GamePadInput`.
- The caller (9b2 / 10a) fills `InputEnv` gamepad values (`block_gamepads_entirely`, `allow_unfocused_input_on_gamepad`,
  `ingame_fancy_ui_can_cover`, `smart_cursor_wanted_gamepad`, the map values, `dpad_snap_matrix`) and `LocalPlayerFacts`/`ItemFacts`
  gamepad fields, then copies `smart_cursor_wanted_gamepad` and `map_fullscreen_pos` back to `Main`.

## 9a6 status (2026-12-17)

Code commit c361364 (explicit paths). This status: a second commit. Scope as the split table's row 9a6 (not split):
`PlayerInput.cs` 1785-2014 (`ShouldShowInstructionsForGamepad`, `ComposeInstructionsForGamepad`,
`GrappleInstructionOccupied`, `BuildCommand`, `GenerateInputTag_ForCurrentGamemode`, `LocalizeKey`, `GenerateGlyphList`,
`GenerateRawInputList`). No vanilla change, no snapshot, no input bit, no CALL op, no command kind, no new dependency.
`trs_ui` is not changed.

**Files**
- `rust/crates/trs_input/src/instructions.rs` (new): the functions above; `InstructionEnv` (caller facts, each field names
  its C# read; `Default` is vanilla's initial state, `spectating` -1, smart interact ids -1); `InstructionItem` (type,
  damage, ammo, createTile, createWall, `HasRightFire`); the trait `InstructionLookup` (`text`, `glyph_tag`,
  `link_instructions`). 29 tests.
- `rust/crates/trs_input/src/lib.rs` (module line `pub mod instructions;`).

**Caller inputs and outputs**
- `compose_instructions_for_gamepad(state: &InputState, profile: &PlayerInputProfile, env: &InstructionEnv, lookup)` ->
  `String`. The state supplies `in_building_mode()`, `using_gamepad()` and `grapple_and_interact_are_shared`; the profile
  supplies `CurrentProfile` (the caller passes the current one).
- `InstructionLookup` implemented by the caller: `text(key)` is `Language.GetTextValue(key)`; `Lang.misc[n]`,
  `Lang.inter[n]`, `Lang.menu[n]` are the keys `LegacyMisc.n`, `LegacyInterface.n`, `LegacyMenu.n` (Lang.cs 514-520);
  `glyph_tag(key)` is `GlyphTagHandler.GenerateTag(string)` (for the real game: `trs_ui::chat_glyph::glyph_tag_for_key`,
  which has the same 26 entries as GlyphTagHandler.cs 160-215); `link_instructions()` is `UILinkPointNavigator.GetInstructions()`
  (a caller value until 9c1b).
- `generate_input_tag_for_current_gamemode(state, profile, tag_for_gameplay, trigger, lookup)`: glyph list when the gamepad
  is in use, raw names of the keyboard binding otherwise.

**Tests and checks run**
- `cargo build --release --workspace` (from `rust/`): Finished, no error; `trs_input` no warning.
- `timeout 100 cargo test --release --lib -p trs_input`: 222 passed, 0 failed, 1 ignored (`write_rust_dumps`); 193 at 9a5,
  +29 new.
- The English texts come from the reference copy of the game (`terraria-reference/decompiled/Terraria.Localization.Content.en-US.Legacy.json`
  for `LegacyMisc`, `LegacyInterface`, `LegacyMenu`; `Terraria.Localization.Content.en-US.json` for `Game.GamepadSpectate*`,
  `UI.ActionAltAction`, `UI.LookAheadGamepadInstruction`, `Controls.*Click`). Those JSON files have trailing commas; the
  read was by regex, not by a JSON parser.
- The fifteen gamepad hint states (tests `state_01` .. `state_15`), each expected string derived by hand from the C#
  branches and the Redigit gamepad rows of `presets_gen.rs` (lines 64-96). Each test names the state in its title. Extra
  tests (16-21, the grapple occupancy rules, `should_show_instructions_for_gamepad`, `localize_key`, `build_command`
  quirks, the glyph and raw lists, the tag per mode, and `build_command` over the four presets with each preset's
  Jump and UI Inventory rows, lines 70/168/265/362 and 92-93/190/286-287/383-384).

**Not run**
- The T1 extension (print `ComposeInstructionsForGamepad` per scripted state) is NOT in `csharp/spike/headless/InputProbe.cs`:
  the file has no instruction code (the brief said it was written; it was not). I did not write it: it needs the game
  fixture for each state (`Main.LocalPlayer`, `WiresUI`, `SmartInteract*`, `Lang`), and it could not be compiled here.
  Owed at the 9f1 checkpoint, with the probe's fixture for the 15 states.
- No vanilla dump, no probe, no oracle. The C# was not built (no C# changed).

**Gaps and open questions**
1. The 15 states are my own list (the plan names the count but not the states). Please confirm them or give the list.
2. Short-circuit: the caller evaluates `CanTogglePanControlModeWithInteract()` and `QuickGrapple_GetItemToUse()` (and
   `AnyoneToSpectate()`, `CanWormholeToSpectating()`, `GetInstructions()`) as values. Vanilla evaluates them only in some
   branches; a caller with side effects must evaluate them lazily as the C# does (the navigator text especially).
3. `SteamDeckIsUsed` is taken as false (D3, Steam absent): `ShouldShowInstructionsForGamepad` is `UsingGamepad`.
4. The glyph table is not in `trs_input` (no dependency on `trs_ui`). The test copy is the 26 entries of
   `trs_ui::chat_glyph::GLYPH_KEYS`, and the caller's `glyph_tag` must be `chat_glyph::glyph_tag_for_key` in the wiring.
5. `trs_ui::controls_items::gen_input` already builds a similar glyph list for the controls screen; it is not switched to
   this module (no trs_ui change in 9a6).
6. `ui_link` branch: `GetInstructions()` is the navigator's text, so the branch is right only with 9c1b.

**Vanilla differences:** none intended.

**Handoff to 9a7 and 9a8 (and 9c3b, 8e1k wiring)**
- The strings are ready for the callers: `compose_instructions_for_gamepad` (`DrawGamepadInstructions`, 8e1k) and
  `generate_input_tag_for_current_gamemode` (keybinding items, link point strings). The 10 spaces, the `"   "` separator and
  the "/" quirks are in `build_command`.
- The caller implements `InstructionLookup` once (text from `trs_lang`, the glyph from `chat_glyph`, the navigator text
  from 9c1b) and fills `InstructionEnv` from `Main`, `Main.LocalPlayer` and `WiresUI` each tick, evaluating the lazy reads as
  the C# does.
- Next, the T1 extension for the 15 states is owed at 9f1 (see Not run).

## 9a7 status (2026-12-17)

Code commit e7559f3 (explicit paths). This status: a second commit. Scope as the split table's row 9a7 (not split):
`LockOnHelper.cs` 1-538 (modes, target search, `Update`, `HandlePressing`, `CycleUseModes`, `PredictedPosition`, the lock
position written to the mouse, `Draw` 413-494) and `SmartSelectGamepadPointer.cs` 1-68. No vanilla change, no snapshot,
no new input bit, no CALL op, no command kind, no new dependency (`trs_input` depends on no crate; the caller implements
`LockOnEnv`). The FNA source was not read in this sub-step (the 9a0b facts were enough; see the open question on
`Vector2.Normalize`).

**Files**
- `rust/crates/trs_input/src/lock_on.rs` (new, about 1,270 lines with the tests): `LockOnMode`, `LockOnNpc` (the NPC
  fields the lock-on reads, with `center`, `top`, `hitbox`, `distance`, `direction_from` as `Entity` does), `LockOnPlayer`
  (`center`, `dead`, `grav_dir`, `held_item_type`, `direction_to`), `Rect` (`Intersects`), `centered_rectangle`
  (`Utils.CenteredRectangle`), `LockOnDraw` (one draw call), the trait `LockOnEnv`, and `LockOn` (the statics of
  `LockOnHelper`, with `new(max_npcs)`). `valid_target` and the vector and colour helpers are module functions.
- `rust/crates/trs_input/src/smart_select.rs` (new): `SmartSelectEnv` (the main mouse, screen values, `gravDir`,
  `controlTorch`, `Main.SmartCursorIsUsed`, `RenderZoom.X`), `SmartSelectGamepadPointer` (`from_state`, `should_be_used`,
  `get_pointer_position`, `lookup_target_tile`), `DIST_UNIFORM` (80, 64).
- `rust/crates/trs_input/src/lib.rs`: the two module lines and a doc paragraph.

**Caller inputs and outputs**
- `LockOnEnv` (every method read at call time): `npcs()` (`Main.npc`), `player()` (`Main.player[myPlayer]`),
  `mouse_world()`, `max_world_view_size()`, `screen_position()`, `screen_height()`, `game_menu()`, `in_world(x, y, fluff)`,
  `solid_tile(x, y)`, `can_hit(a, b)` and `can_hit_line(a, b)` (zero-size bodies, as the C# calls pass 0, 0),
  `sub_light(pos)` (`Lighting.GetSubLight`, as an (x, y, z) triple), `npc_location(npc)` (`NPC.GetNPCLocation` with
  `seekHead: true`, `averageDirection: false`), the four `ItemID.Sets` reads (`lock_on_aim_above`,
  `lock_on_aim_compensation` as `Option<f32>`, `never_locks_on`, `lock_on_ignores_collision`), `our_favorite_color()`,
  `global_time_wrapped_hourly()`, `lock_on_cursor_width()` (the texture width).
- Inputs from `InputState`: `using_gamepad()` (`CanUseLockonSystem`), `writing_text`, `mouse_x`/`mouse_y` and the
  lock-on cache methods (9a4b), `smart_select_size`/`smart_select_center` (9a5), `smart_cursor_is_used` comes from the
  caller (it is an `InputEnv` value, so it is in `SmartSelectEnv`).
- `LockOn::update(triggers, state, env)`: the tick (`Update`). `set_up(&mut state, env)` and `set_down(&state)` return
  `Option<(i32, i32)>`: the `Main.mouseX`/`Main.mouseY` values the caller must copy to `Main` (`None` when there is no
  change). `toggle(force_off, env)` is `Toggle`. `draw(env)` returns `Vec<LockOnDraw>` in vanilla's call order; the texture
  is `LOCK_ON_CURSOR_ASSET` (`Images\UI\LockOn_Cursor`, AssetInitializer.cs 649). Each `LockOnDraw` holds the position,
  source rectangle, colour (RGBA bytes), rotation, origin and scale; effects are none and the layer depth is 0 (vanilla).
- `SmartSelectGamepadPointer::lookup_target_tile(state, env)` returns the tile `(tX, tY)`.

**Tests (21 new; `timeout 100 cargo test --release --lib -p trs_input`: 243 passed, 0 failed, 1 ignored; 222 before)**
- Target choice, three layouts times three player positions, both modes (`target_choice_three_ds_and_closest_over_three_layouts_and_three_positions`).
  Each expectation is a hand derivation from `GetClosestTarget` (353-384) with the angles written in the test comments.
  Layout A (row), B (scattered) and C (town NPC, dead NPC, out-of-range NPC and a valid NPC as the excluded cases) are
  in `layout_row`, `layout_scattered` and `layout_mixed`. Mouse fixed at (600,300).
- `mixed_layout_targets_list_keeps_only_valid_npcs_in_range` (targets `[1, 4]`; unlit NPCs excluded), `valid_target_rules`.
- `handle_pressing_threedS_selects_then_cycles_off`, `handle_pressing_focus_cycles_to_the_next_npc_index`,
  `handle_pressing_target_closest_toggles`, `cycle_use_modes_order`.
- `update_hold_time_in_focus_mode`: the press tick also takes one from the 40-tick lifetime (Update 147-151 runs after
  `HandlePressing`), so the lock stays on for 39 held ticks and switches off on the next (test-derived; the code is the C#
  order).
- `update_requires_the_gamepad_and_sets_can_lock_on`: keyboard gives nothing; the hit test, `LockOnIgnoresCollision` and
  `NeverLocksOn` decide `_canLockOn`.
- `predicted_position_*`: plain centre; aim above two tiles (y 300 to 268, a solid tile stops it); the compensation by hand
  (478.76, 235.07); the seek-head velocity term (500, 331.82).
- `set_up_and_set_down_move_and_restore_the_mouse` (the screen offset (100, 50): mouse (620, 250); the cache restores
  123, 77), `set_up_flips_y_when_gravity_is_reversed`.
- `draw_one_target_values`: one target, six draws (no plate, three rings of two); the first ring draw has position
  (500, 320), rotation pi, origin (20, 6), scale (0.18229, 0.31429), colour (9, 14, 18, 20). Colours are worked through the
  `Color` truncations (in the test comment). `draw_nothing_in_a_menu`.
- `smart_select`: `should_be_used` (four cases), `pointer_position_by_hand` (three cases incl. the zoom), the tile lookups
  without and with the pointer and with the reversed gravity.
- Build: `cargo build --release --workspace` (from `rust/`) finished with no error and no warning in `trs_input` (the
  warnings in `terraria_rs` and `trs_client` are older).

**Not run**
- The T1 extension for lock-on (`LockOnHelper.AimedTarget`, `_canLockOn`, the mouse override, in `csharp/spike/headless/InputProbe.cs`)
  is NOT written: the probe needs game fixtures (`Main.npc`, `Main.player`, the item sets, `Collision`), which the
  probe does not yet have. Owed at the 9f1 checkpoint, with the lock-on fixture set.
- The draw equality with the 8a recorder (layer 5 plate and cursor) is not checked: it needs the vanilla dump and the
  recorder run. Owed with the same fixtures.
- No vanilla dump, no probe, no oracle, no C# build (no C# changed).

**Gaps and open questions**
1. Vanilla throws a NullReferenceException in `Update` at `aimedTarget.Center` (LockOnHelper.cs 168) when the aimed target
   is null after the TargetClosest re-enable (`SetActive(CanEnable())` can enable a lock on a new target while the aimed
   variable read at 153 is null) and the first three tests fail. The port counts that fourth test as false instead of
   crashing. Please decide: keep the non-crash (my default) or match the throw.
2. `CycleTargetFocus` and `CycleTargetThreeDS` read `_targets[_pickedTarget]`, which throws in vanilla when the index is
   out of range; the port reads -1 there. Not reachable through `SetActive` (an enabled lock always has a picked target),
   so it is a guard only.
3. `Vector2.Normalize` is written as XNA's form: the length is taken as a reciprocal and multiplied in (`1f / sqrt`).
   This is from the XNA convention, not checked against the FNA source here. It can differ in the last bit from a division
   by the length; the tests use tolerances for the derived values. To settle it, read FNA's `Vector2` (reference only) or
   let T2 measure it at 9f1.
4. `SetLockPosition` casts the floats to `int` with `as` (saturating in Rust); C# `(int)` of an out-of-range float is
   unspecified. Mouse positions are on screen, so this is not expected to matter.
5. `Draw` keeps two vanilla quirks: `num5` (the size factor of the cursor ring) is declared outside the NPC loop, so a
   small NPC shrinks the rings of every later NPC too; and `flag` (line 439) is never set, so its branch is not ported.
6. The `Color` constructor from floats (0.75, 0.8, 1.0 are the only values used here) is taken as `(byte)(value * 255)`;
   every value used here gives the same result under truncation or rounding.
7. Nothing is wired yet: the caller implements `LockOnEnv` from `Main`, `Main.npc` and `Collision` (a later sub-step with
   the NPC data, or the client wiring); the caller also copies `set_up`/`set_down` results to `Main.mouseX`/`mouseY` and
   sends `draw` to the layer 5 drawing. `LockOn` is not yet owned by any caller.

**Vanilla differences:** none intended. Gap 1 is a crash path that the port does not reproduce (open question 1).

**Handoff to the next sub-step (9a8, then 9c1a)**
- `LockOn` and `SmartSelectGamepadPointer` are complete as pure Rust. The next consumer is the wiring: the caller implements
  `LockOnEnv` (NPC rows as `LockOnNpc`, the local player as `LockOnPlayer`, `Collision` as `can_hit` and `can_hit_line`,
  `WorldGen` as `in_world` and `solid_tile`, the `ItemID.Sets` reads); it calls `update` once per tick after the input
  update, `set_up` before the mouse is read, `set_down` after it, and `draw` in the layer 5 pass.
- The T1 lock-on extension and the 8a draw equality are owed at 9f1 (see Not run).

## 9a8 status (2026-12-17)

Code commit 9fcf841 (explicit paths). This status: a second commit. Scope as the split table's row 9a8 (not split), with
two additions the C# needs: the key block `Player.cs` 25280-25369 (the keys 1-0, the three radials' per-tick order,
`selectedItemState.Select`) and the scroll branch 25370-25404 (which calls `HandleHotbarControls` only under its gate).
Line correction: the row's 24352-24436 is `TryInterruptingItemUsage` (header at 24351); `HandleHotbarControls` is at
32072-32102 and `ClampHotbarOffset` at 32201-32212. No vanilla change, no snapshot, no new input bit, no CALL op, no
command kind, no new dependency (`trs_input` depends on no crate; `trs_ui` is not changed). FNA source not read (not needed).

**Files**
- `rust/crates/trs_input/src/selection_radial.rs` (new): `SelectionMode`, `SelectionRadial` (`new`, `selected_binding`,
  `selected_item`, `update`, `change_binding`, `change_selection`, private `bind`, `draw_mode`, `copy_to`), `PlayerRadials`
  (`DpadRadial`, `CircularRadial`, `QuicksRadial`, Player.cs 783-787), `Thumbsticks` (`left`, `right`, as `(f32, f32)`),
  `radial_opacity_step` (ItemSlot.cs 3830 and 3867), `RadialLayerValues` and `radial_layer_values`. Float helpers:
  `length`, `rotated_by` (double cos and sin, cast to f32, Utils.cs 1752), `to_rotation` (Utils.cs 1729).
- `rust/crates/trs_input/src/hotbar_controls.rs` (new): `HotbarEnv` (the `Main` and `PlayerInput` reads), `SelectedItemFacts`
  (the `selectedItemState` reads), `QuickRadialAction`, `HotbarKeysOut`, `clamp_hotbar_offset`, `hotbar_keys_and_radials`
  (25280-25369), `hotbar_controls_run` (the gate of 25370-25404), `handle_hotbar_controls` (32072-32102),
  `try_interrupting_item_usage` (24351-24436).
- `rust/crates/trs_input/src/lib.rs`: two module lines and a doc paragraph.

**Caller inputs and outputs**
- `hotbar_keys_and_radials(triggers: &TriggersPack, radials: &mut PlayerRadials, facts: &SelectedItemFacts, env: &HotbarEnv,
  radial_should_be_used: bool, sticks: Thumbsticks) -> HotbarKeysOut`. Output `select: Option<i32>` is the
  `selectedItemState.Select(num7)` call (only when `num7 >= 0`), `quick_action: Option<QuickRadialAction>` is the action the
  caller runs (`QuickMount`, `QuickHeal`, `QuickBuff`, `QuickMana`, Player.cs 25344-25360). The whole block is skipped when
  a chat, sign or chest is open (25281); then the radials are not updated either (vanilla).
- `hotbar_controls_run(env)`: true when `HandleHotbarControls` runs (no fullscreen map, no capture, no hovered hair window,
  no open inventory; Player.cs 25370-25404). The caller computes `hair_window_hover` as vanilla's `flag7`
  (`Main.hairWindow && rectangle.Contains(Main.MouseScreen)`, with the texture size).
- `handle_hotbar_controls(triggers: &mut TriggersPack, profile, facts, env, radial_should_be_used: &mut bool) -> Option<i32>`:
  the `Select` argument, or None. It writes `triggers.current.hotbar_scroll_cd` (2 and 8) and `radial_should_be_used`.
  ORDER: the caller applies the keys' `Select` to `SelectedItemState` first, then passes `facts.hotbar` as it is after
  that (vanilla's `selectedItemState.Hotbar` is read at the call).
- `try_interrupting_item_usage(triggers, profile, env, held_projectile_interruptible) -> bool`: true when the caller must
  call `Interrupt` on the held projectile. `held_projectile_interruptible` is `heldProj > -1 && IsInterruptible(this)`.
- `radial_layer_values(using_gamepad, &triggers.current, &radials) -> RadialLayerValues`: the fields of
  `trs_ui::radial_hotbars::RadialInput` this crate owns (`using_gamepad`, `radial_hotbar_trigger`, `radial_quickbar_trigger`,
  `circular`, `quicks`). The caller adds `screen`, `mouse_text_color`, `inventory`, `quick_heal`, `quick_mana` (trs_ui
  values; the quick heal and mana items come from the caller).
- `radial_opacity_step(opacity, held)`: `held` is `UsingGamepad && Current.RadialHotbar` (or `RadialQuickbar`).

**Client-kept structs (no new value kept outside the existing ones)**
- `PlayerRadials` (three `SelectionRadial`s; Player fields in vanilla, so the client keeps them on the local player).
- `InputState.hotbar_radial_should_be_used` (input_state.rs 464, default true as `MiscSettingsTEMP` line 24) is the
  `radial_should_be_used` argument; it already exists from 9a4a.
- The opacities of the two radials stay in the caller (trs_ui `RadialState` today; see the duplicate rule below).

**Tests (36 new; `timeout 100 cargo test --release --lib -p trs_input`: 279 passed, 0 failed, 1 ignored; 243 before)**
- `selection_radial`: sizes (4, 10, 4) and empty bindings; `change_selection` toggles; Dpad4 selects on `JustPressed` only;
  `change_binding` binds, unbinds, moves between radial slots and is a no-op for item slots 50+ and for circular; `draw_mode`;
  `copy_to`. Circular: stick up (0,-1) gives slot 0, stick down (0,1) gives slot 5 (worked by hand: rotation -72 deg, then
  `ToRotation` -162 or 18 deg, plus 180, divided by 36 deg); a 0.2 stick keeps the selection; release keeps it; the left
  stick is the fallback; no trigger means only the bindings are rewritten (`i`). Quicks: up gives slot 0 and down gives
  slot 2 (rotation -45 deg; 45 and 225 deg divided by 90); release deselects; a short stick keeps the selection. Opacity:
  0 to 0.25, 0.5, 0.75, 1.0, 1.0 when held; 1.0 to 0.85 and 0.7 released; 0.1 to 0 (ItemSlot 3830, 3867). Layer values.
- `hotbar_controls`: clamp wraps; keys 1, 3, 10 select 0, 2, 9; the last key pressed wins; chat, sign and chest disable
  the block; an unbound dpad radial overrides a key with -1 (25299-25305); a bound item of 10 or more goes to the hotbar
  (25362-25364); the circular fallback sets its selection (25312-25316); quick actions and the hotbar-radial exception;
  wheel 120 steps (-120 gives +1; wraps 0 to 9; 240 gives 2); wheel ignored in fancy UI and options; plus tap steps on
  release with cooldown 8 (cooldown 1 blocks); holding past the hold time (20 > 16) sets the radial flag and cooldown 2
  with no step; without a hold time plus and minus step while held; wheel and plus add in one tick; the controls gate;
  the interrupt: not interruptible never; keys always; the wheel not with the inventory open; release versus held with
  the hold time; cooldown zeroes the steps; the map blocks the wheel interrupt.
- Derivations are in the test comments (hand arithmetic from the C# lines). The default hold time is 16 (`profile.rs`
  `new`), checked by an assert.

**Build:** `cargo build --release --workspace` (from `rust/`): finished, no warning in the new files (the warnings in other
crates are older).

**Not run**
- The T1 extension for the radials and the hotbar keys (per-tick `selectedItem` over a script of keys 1-0, plus/minus, wheel
  steps and radial opacities against the vanilla dump) is NOT written or run. It needs the `InputProbe` fixtures (the
  radial bindings, `SelectedItemState`, the held projectile, `Main` screen flags), which the probe does not yet have. Owed at
  the 9f1 checkpoint with the T1 extension of 9a7 (lock-on).
- No probe, no oracle, no C# build (no C# changed).

**Gaps and open questions**
1. `SelectedItemState` (Player.cs 399-552: `Select`, `Update`, the buffered and overridden selection, `OnSelectionChanged`)
   is NOT ported in this sub-step; it is not in the row's scope. The caller applies the `Select` calls in order. Without the
   state machine the wiring cannot be exact; decide whether it is 9a8b or part of 9f1 (the session that owns
   `selected_item` for the sim).
2. The `ChangeSelection(-1)` and `Update` order is kept inside `hotbar_keys_and_radials`; nothing else may call the radial
   methods for the same tick.
3. The C# `ClampHotbarOffset(num)` before the interrupt's `flag2` (24424-24430) has no effect on the test (its result is
   discarded): the port tests only that `num != 0`.
4. The big `controls` test at Player.cs 17198 (the list that includes the hotbar keys and `ScrollWheelDelta != 0`) is outside
   this row; it belongs to the player's item-use code, not ported here.
5. Opacity duplicate: `radial_opacity_step` here and `trs_ui::radial_hotbars::opacity_step` have the same rule (checked by
   hand against ItemSlot 3830 and 3867). The wiring must use one of them, not both with different inputs.
6. The quick heal and quick mana items (`QuickHeal_GetItemToUse`, `QuickMana_GetItemToUse`) and the quick actions' effects
   (`QuickMount`, `QuickHeal`, `QuickBuff`, `QuickMana`) are the caller's; only the choice is returned here.

**Vanilla differences:** none intended. Integer division `/ -120` is truncating in both C# and Rust; `Vector2` arithmetic is
f32 in the same order; `RotatedBy` takes the angle as a double.

**Handoff to the next sub-step (9a8 is the last of 9a; next is 9c1a, which needs no radial value)**
- `hotbar_controls.rs` and `selection_radial.rs` are pure Rust. Wiring (9f1 or the client): call order per tick is the key
  block, then `Select` of its output, then (when `hotbar_controls_run`) `handle_hotbar_controls` and its `Select`, then the
  `SelectedItemState` update (gap 1), then `try_interrupting_item_usage` for the held projectile.
- The T1 extension of the radials and the hotbar keys is owed at 9f1 (see Not run).

## 9c1a status (2026-12-17)

Code commit cb4601d (explicit paths). This status: a second commit. Scope as the split table's row 9c1a: `GamepadPointID.cs`
1-510 and `GamepadPageID.cs` 1-68 through `tools/gen-gamepad-ids.py`; `UILinkPoint.cs` 1-57 and `UILinkPage.cs` 1-169 by hand.
No vanilla change, no snapshot, no input bit, no CALL op, no command kind, no dependency (std only). `pristine/` not edited.
FNA not read (not needed).

**Files**
- `tools/gen-gamepad-ids.py` (new): writes and `--check`s `gamepad_ids_gen.rs`. It parses only the ranges 1-510 and 1-68 and
  stops on any line that is not a `public const int` line or structure (namespace, class, braces, blank), on a count other
  than 253 points and 32 pages, and on duplicate identifiers or SCREAMING names.
- `rust/crates/trs_input/src/gamepad_ids_gen.rs` (new, generated): `pub mod point` (253 `i32` constants, `ALL` as
  `(C# identifier, value)` pairs) and `pub mod page` (32 constants, `ALL`). Names: `EndUp` gives `END_UP`, `NPCHousing` gives
  `NPC_HOUSING`, `Inventory0` gives `INVENTORY0`. No computed values exist in these two files (all literals), so no lookup
  function beyond `ALL`.
- `rust/crates/trs_input/src/ui_link.rs` (new, by hand): `LinkEnv` (the context), `UILinkPoint`, `LinkMap`, `UILinkPage`.
- `rust/crates/trs_input/src/lib.rs`: two module lines and a doc paragraph.

**The context (design, for 9c1b and 9c4+)**
- `trait LinkEnv { fn change_point(&mut self, point_id: i32); fn change_page(&mut self, page_id: i32); fn host(&mut self) -> &mut dyn Any; }`.
  `change_point` and `change_page` are `UILinkPointNavigator.ChangePoint` and `ChangePage`; the page's travel and swap methods
  call them. `host` is the game state; the 9c4+ handlers downcast it to the caller's host struct. Nothing in `trs_input`
  knows the host type.
- Handler types: `PointText = FnMut(&mut UILinkPoint, &mut dyn LinkEnv) -> String`; `PageAction` (Update, Enter, Leave,
  TravelEvent); `PageFlag` (IsValid, CanEnter); `PageText` (SpecialInteracts, SpecialInteractsLate); `ReachEnd`
  (`(page, env, current_point, next)`); `PageMove` (`(page, env, direction)`).
- Subscription: `page.on_update(f)`, `on_enter`, `on_leave`, `on_travel`, `on_is_valid`, `on_can_enter`, `on_reach_end`,
  `on_page_move_attempt`, `on_special_interacts`, `on_special_interacts_late`; `point.on_special_interacts(f)`.
- Multicast: C# `event` is multicast, so each event keeps a list. Action events call all handlers in order. Func events
  return the LAST handler's value (what a C# multicast `Func` returns) and the default with none (`true`, `true`, `""`).
- Borrowing rule for the navigator (9c1b): a page that runs is `&mut`, and `env.change_point` reaches the navigator's
  registry, so the navigator takes the page out of its registry while it runs and puts it back afterwards.

**Caller inputs and outputs**
- `UILinkPoint::new(id, enabled, left, right, up, down)`; `unlink()` sets left -3, right -4, up -1, down -2 (kept: enabled,
  position, page). `set_page`, `page()`, `position: (f32, f32)`.
- `LinkMap`: `add(key, point)` panics on a duplicate key (C# `Add` throws); `set(key, point)` replaces in place or appends;
  `get`, `get_mut`, `contains_key`, `len`, `iter()` in insertion order; `Index` and `IndexMut` panic with
  "KeyNotFoundException" as C# does. The key is separate from `point.id`, since `UILinksInitializer` adds points under keys
  that differ from their `ID` (pristine `UILinksInitializer.cs` 228: `cp2.LinkMap.Add(num2, uILinkPoint)`).
- `UILinkPage::new()` (ID 0) and `with_id(id)`; `page_on_left` and `page_on_right` -1, `default_point` and `current_point` 0.
  `update`, `leave`, `enter`, `is_valid`, `can_enter`, `travel_up/down/left/right`, `swap_page_left/right`,
  `special_interactions`, `special_interactions_late`.
- Travel, as the C#: a negative next runs `ReachEndEvent(CurrentPoint, next)` and then `TravelEvent` ONLY when a `ReachEnd`
  handler exists (with none, nothing runs, not even `TravelEvent`); a non-negative next runs `ChangePoint(next)` then
  `TravelEvent`. Travel from a current point that is not in the map panics (C# `KeyNotFoundException`).
- Swap: `OnPageMoveAttempt(-1 or 1)` when subscribed, then `ChangePage(PageOnLeft or PageOnRight)`.

**Pristine facts checked**
- `grep LinkMap.Remove|Clear` in pristine is empty; so the insertion-order `LinkMap` matches Dictionary enumeration.
  `Remove` would need Dictionary's slot reuse, which is not built (it has no caller).
- 29 `UpdateEvent +=` sites and 50 `Unlink()` sites exist in pristine; the 9c4+ pages use them.

**Tests (15 new; `timeout 100 cargo test --release --lib -p trs_input`: 293 passed, 0 failed, 1 ignored; 279 before)**
- `id_tables_equal_pristine`: re-derives both C# files from `pristine/` (line scan of `public const int`) and compares the
  generated `ALL` tables in order (skipped, with a message, when `pristine/` is absent); `END_LEFT == -3`, `MAIN_MENU == 1000`.
- `point_unlink_and_neighbours`; `point_special_interactions_last_wins` (last wins, the host is reached through the env).
- `link_map_order_and_keys` (insertion order, key apart from id, `set` in place); `link_map_add_duplicate_panics`.
- `travel_to_point_calls_change_point_then_travel_event`; `travel_to_end_without_reach_end_runs_nothing` (no
  `TravelEvent` without a `ReachEnd` handler); `travel_to_end_with_reach_end_gets_point_and_end` (four directions, the
  (current, end) pairs, TravelEvent 4 times); `unlink_point_then_travel_ends` (-3 and -1); `travel_from_missing_point_panics`.
- `page_defaults_and_swaps` (ID 0, -1 neighbours, the move attempt -1 then 1, the change_page calls);
  `update_enter_leave_run_in_order_and_flags_default` (multicast order; IsValid and CanEnter default true);
  `update_rewrites_link_map_through_page_argument`; `func_events_return_the_last_handler`.
- Derivations: the C# bodies were read line by line (UILinkPage.cs 1-169 and UILinkPoint.cs 1-57); the travel rule above is
  the private `Travel(int next)` method (UILinkPage.cs 129-150).

**Build:** `cargo build --release --workspace` (from `rust/`): finished, no error. `python3 tools/gen-gamepad-ids.py --check`:
up to date.

**Not run**
- No probe (T3 `UiLinkProbe` is 9c1b's and the page fixtures are 9c4+'s), no oracle, no C# build (no C# changed).
- The navigator, `ChangePage`/`ChangePoint` and the `CanEnter` check inside them are not built (9c1b).

**Gaps and open questions**
1. `UILinkPage.SpecialInteractions` and `SpecialInteractionsLate` are kept as two events, as in C#; the navigator (9c1b)
   concatenates them in `GetInstructions` (UILinkPointNavigator.cs 447-449).
2. Re-entrancy: while an event runs, its list is out of the page. A handler that calls the same event on the same page runs
   no handler of that event (vanilla would). Nothing in pristine does this as far as the 9c1a read shows; 9c4+ should check
   the handlers they write.
3. The `host()` downcast is a runtime check (`downcast_mut::<T>()`): a handler written against the wrong host type panics
   at its first run, not at compile time. The host struct should be fixed in 9c1b.
4. Mod ids: the generated tables are vanilla only. The ids from 10,000 for mods are the plan's rule (confirm with the loader, step 14).

**Vanilla differences:** none intended. `Vector2` is `(f32, f32)` as elsewhere in `trs_input`; the position is not used by
this sub-step.

**Handoff to the next sub-step (9c1b: the navigator)**
- Build `UILinkPointNavigator` over `UILinkPage` and `UILinkPoint` with `LinkEnv`: `Pages` and `Points` registries (the
  navigator takes a page out while it runs), `CurrentPage`, `OldPage`, `OverridePoint`, `ChangePage` (CanEnter and the sound
  call stay in the caller's env or in the navigator's own sound hook), `ChangePoint`, `ProcessChanges`, `GoToDefaultPage`,
  `Update`, the directions, `SuggestUsage`, `DrawLinks`.
- Define the host struct the 9c4+ handlers will downcast to (the `Main` reads and writes), in 9c1b or 9c4a, before any page
  handler is written.
- Use `ids` from `gamepad_ids_gen::point` and `page`, not literals.

## 9c1b status (2026-12-17)

Code commit 7db65b3 (explicit paths). This status: a second commit. Scope as the split table's row 9c1b:
`UILinkPointNavigator.cs` 1-595 (`Shortcuts`, `Available` through `DrawLink`) and `GamepadMainMenuHandler.cs` 1-107, plus the
T3 probe. No snapshot, no input bit, no CALL op, no command kind, no dependency (std only). `pristine/` not edited. FNA not
read (not needed here). Line numbers below are the pristine ones (`Update` 222-423, `GoToDefaultPage` 153-220,
`ChangePage` 515-523, `ChangePoint` 525-533, `ProcessChanges` 535-556, `DrawLinks` 558-575, `DrawLink` 577-595).

**Files**
- `rust/crates/trs_input/src/link_navigator.rs` (new, about 1,130 lines with tests): `UiLinkNavigator` (the struct; no
  globals), `Shortcuts` (29 fields, C#'s defaults), `NavigatorEnv` (the caller snapshot; each field names its C# read),
  `NavigatorOut` (the out values), `NavCx` (env, host, out for one call), `LinkPointOut`, `LinkLine`, `TileEntityKind`.
- `rust/crates/trs_input/src/main_menu_handler.rs` (new, 117 lines): `GamepadMainMenuHandler` (statics as public fields).
- `rust/crates/trs_input/src/link_replay.rs` (new, 342 lines): the three-page fixture (`three_page_fixture`), the script
  parser, `run_script`, the line format (`TickState::line`), and the hand-derived test.
- `rust/crates/trs_input/src/ui_link.rs` (9c1a file, edited): `LinkEnv::settle` (a defaulted method) and `LinkMap::iter_mut`;
  the page's handler loops, `change_page` and `change_point` call `env.settle(self)` after each step (about 13 calls).
- `rust/crates/trs_input/src/lib.rs`: three module lines and a doc paragraph.
- `csharp/spike/headless/UiLinkProbe.cs` (new, 163 lines): T3, `UiLinkProbeProgram`, `BuildThreePages`, the per-tick line.
- `csharp/spike/headless/ui_link_script.tsv` (new): the 17-tick script (right x11 with a stop, a plus and a minus).
- `tools/build-ui-link-probe.sh` (new, from `build-ui-layout-probe.sh`): compiles `UiLinkProbe.cs` with `DrawRecordProbe.cs`;
  output `reports/ui-link-probe/` (gitignored). Written, not run.

**The design (what 9c4+ builds on)**
- Caller inputs (`NavigatorEnv`, one snapshot per call): the `Main` flags and windows (`gameMenu`, `playerInventory`,
  `ingameOptionsWindow`, `inFancyUI`, `clothesWindow`, `hairWindow`, `mapFullscreen`, creative menu, crafting UI, `npcShop`,
  guide and reforge menus, `chest`, `talkNPC`, `sign`, `editChest`, `editSign`, the tile entity kind, `InGameUI.IsVisible`,
  `MenuUI` visible, state and `NoGamepadSupport`), `menuMode`, `UIScale`, screen size, `GlobalTimeWrappedHourly`,
  `InvisibleCursorForGamepad`, `PlayerInput`'s `UsingGamepad`, `CurrentInputMode`, `NavigatorRebindingLock`, `InBuildingMode`,
  the cursor mode, `InvisibleGamepadInMenus`, `MouseX/Y`, `InventoryMoveCD`, `UsingDpadMovekeys`, `DrawLinkPoints`.
  `UsingGamepadUI` is derived from `current_input_mode`.
- Caller state written in place: `&mut TriggersSet` (`ConsumeSuggestion` sets `UsedMovementKey`; the rest of the tick reads it).
- Out values (`NavigatorOut`, one per call, read after): `mouse` (`PlayerInput.MouseX/Y`; the main menu also sets
  `Main.mouseX/Y`), `menu_focus` (`Main.menuFocus = -1`), `positions` (`LinkPointOut` records of `SetPosition`), `sounds`
  (sound 12 on a page change), `clear_release_inventory`, `clear_release_use_tile`, `lock_gamepad_tile_use`, `cache_position`
  (`NavigatorCachePosition` / `UnCachePosition`), `lines` (`DrawLinks`, colours as `[r, g, b, a]`; a line drawn with one colour
  has the same `color_to`, as `DebugVisualizer.AddLine` does with the default colour).
- Returned: `get_instructions` returns its string; `get_position` returns the position divided by UIScale.
- `apply_positions(&[LinkPointOut])` writes recorded positions to their points. The navigator never does it by itself.
- Running pages: a page's handlers run with the page out of the registry (`call_page`). `change_point` and `change_page`
  from a handler are queued and applied by the page's `settle` right after the step, with the running page at hand.
  `ChangePoint` from a travel handler is therefore applied before the travel event, as in vanilla.
- Points: the navigator's `Points` is a map from key to page ID. The point itself lives in its page's `LinkMap` (one owner).

**Tests (`timeout 100 cargo test --release --lib -p trs_input`: 307 passed, 0 failed, 1 ignored; 293 before)**
- `link_replay`: `three_page_script_matches_the_hand_derivation` (the 17 ticks of the script: cur, old, point, override,
  xcd, ycd, plcd, prcd; the mouse for ticks 1 and 2), `line_format_is_the_documented_one`,
  `the_checked_in_script_parses_with_ticks_in_order`, `a_bad_tick_order_is_rejected`, `a_missing_header_is_rejected`,
  `the_fixture_registers_three_pages_with_their_defaults`. The derivation is written in the test's comment with the pristine
  line numbers (cooldown reset, decrement, the travel block 365-384, the page swap at 386-388 and the flag3 block 322-358,
  `ChangePage` 515-523, `ProcessChanges` 535-556, `Travel` UILinkPage.cs 129-150).
- `link_navigator`: `shortcuts_defaults_are_vanillas_initialisers`, `available_follows_the_open_windows`,
  `go_to_default_page_maps_what_is_open`, `set_position_records_and_does_not_write`,
  `get_position_divides_and_falls_back_twice` (the second division of the fallback), `register_page_rejects_a_duplicate_point`,
  `force_cooldown_sets_both_and_remembers_the_input`, `shortcut_flags_reset_at_the_end`.
- The 9c1a tests still pass (the `settle` default leaves them unchanged).

**Build:** `cargo build --release --workspace` (from `rust/`): finished, no new warning in `trs_input`. The warnings in
`terraria_rs` and `trs_client` are older.

**Not run**
- The probe `UiLinkProbe.cs` is not compiled and not run; `tools/build-ui-link-probe.sh` is `bash -n` clean only. The C# build
  scripts (`build-server.sh`, `build-host.sh`) were not run: the probe is not in them.
- No oracle, no sweep, no comparison with vanilla's output. The Rust replay runs the script; vanilla's run is the user's check
  when the probe is built (`UI_LINK_SCRIPT=csharp/spike/headless/ui_link_script.tsv`, the lines with `[ui-link] ` removed,
  then compared with the Rust lines).
- `GamepadMainMenuHandler` has no unit test (its code is the C# line by line; the page 1000 points come with 9c4a's fixtures).

**Gaps and open questions**
1. Settle timing: a change requested in the middle of a handler is applied when that handler returns (`settle` after each
   handler). The handler itself sees the old page state until then. Vanilla applies it at once. No pristine handler is known
   to read the point after its own `ChangePoint`; 9c4+ must check the handlers they write.
2. Nested running pages: a request for a page that is running further up the stack panics (`KeyNotFoundException`). Vanilla
   would just run it. None is expected from the travel and swap paths; 9c4+ check.
3. `NavigatorEnv` is a snapshot. Flags that a handler changes in `Main` during `Update` are read as before the call (for
   example `Main.playerInventory` in the cooldown choice after `Pages[CurrentPage].Update()`). The caller can rebuild the
   snapshot between calls only.
4. `Shortcuts` lives in the navigator (`nav.shortcuts`). The 9c4+ handlers reach it through the host struct or a `LinkEnv`
   accessor; the host struct is not defined yet (the open question of 9c1a, gap 3). Decide in 9c4a.
5. `SetPosition` records and does not write. Until the caller applies the records (`apply_positions`), `Update`'s lerp and
   `GetPosition` read the old positions. The producers (9c4c) must apply them at the same point vanilla writes them.
6. A point whose page runs (out of the registry) reads as absent: `point()` gives None and `GetPosition` gives zero.
7. Mod IDs (from 10,000) are not special here; the page and point IDs are plain integers, as in 9c1a.

**Vanilla differences:** none intended, except the Steam Deck condition of `Update`
(`!SteamDeckIsUsed || PreventCursorModeSwappingToGamepad`): Steam is out of 1.0, so the Steam Deck flag is always false and
`releaseInventory` is always cleared, which is the vanilla result for a non-Deck player.

**Handoff to the next sub-step (9c1b is the last of 9c1; next is 9c2 `UILinkPointNavigator`'s callers, then 9c3a)**
- Use `UiLinkNavigator` with `NavigatorEnv` and `NavCx` (`NavCx::new(env, host, out)`); call `update` once per tick from the
  layer driver (the sim loop calls it in the order of vanilla's `Main`, plan 71's Handoff), then read `NavigatorOut`.
- Pages are registered with `register_page(page, id, true)` in the order of vanilla's `UILinksInitializer.Load`. The
  fixture in `link_replay.rs` is the pattern for the 9c4 fixtures; its T3 probe is `UiLinkProbe.cs` (add the page's
  fixture there).
- Define the host struct (the `Main` reads and writes the handlers need) before any page handler, and decide where
  `Shortcuts` lives (gap 4).
- The replay script format (`link_replay.rs`) is the T3 format: extend it with the fixture name when a page group adds its
  fixture (9c4-9c8), keeping the line format.

## 9c2 status (2026-12-17)

Code commit 413a771 (explicit paths). This status: a second commit. Scope as the split row: `UILinksInitializer.cs` 1-107
(`SomeVarsForUILinkers`, the focus properties, `NothingMoreImportantThanNPCChat`, `HandleSliderHorizontalInput`/`Vertical`,
`CanExecuteInputCommand`) and 2072-2578 (`MoveToArmorIfHighlighted` 2072, `MoveToEquipIfHighlighted` 2102,
`MoveToDisplayDollIfHighlighted` 2144, `MoveToHatRackIfHighlighted` 2185, `TryQuickCrafting` 2205, `CanEnterCreativeMenu` 2235,
the corner wraps 2252-2281, `OnFancyUIPageMoveAttempt` 2283, `FancyExit` 2295, `FancyUISpecialInstructions` 2332,
`HandleOptionsSpecials` 2373). No vanilla change, no snapshot, no input bit, no CALL op, no command kind change, no dependency.
`pristine/` not edited. FNA not read (not needed). `Load()` (cs 105 on) is not in this sub-step.

**Files**
- `rust/crates/trs_input/src/links_initializer.rs` (new, about 1,100 lines with tests): the helpers, `LinkFacts`, `MainState`,
  `LinkHostOut`, `UiCall`, `SliderSet`, `LinkCommandOut`, `LinkHost`, `hsl_to_rgb` (Main.cs 48995-49046).
- `rust/crates/trs_input/src/link_navigator.rs` (9c1b file, edited): `Shortcuts` is now `SharedShortcuts =
  Rc<RefCell<Shortcuts>>` (`new_shared_shortcuts()`), shared with the host. `TileEntityKind` derives `Default`. Behaviour
  unchanged; the four uses in the navigator and its test are `borrow`/`borrow_mut`.
- `rust/crates/trs_input/src/lib.rs`: one module line and a doc paragraph.

**Decision taken: the host struct and `Shortcuts` (the open question of 9c1a gap 3 and 9c1b gap 4)**
- `LinkHost` is the struct every 9c4+ handler downcasts to (`LinkEnv::host`, then `downcast_mut::<LinkHost>()`). It holds:
  `shortcuts: SharedShortcuts` (the navigator's `nav.shortcuts` is a clone of the same cell: build the host with
  `LinkHost::new(nav.shortcuts.clone())`); `facts: LinkFacts` (set by the caller before each call); `main: MainState` (the
  `Main.*` values the helpers read and write; copied in before a call, read back after); `out: LinkHostOut` (drained by the
  caller after the call); `sequenced_craft_current` and `hair_move_cd` (`SomeVarsForUILinkers`, state across calls).
- The helpers that call `UILinkPointNavigator.ChangePoint` return the point (`Option<i32>`); the page handler passes it to
  `LinkEnv::change_point`. Nothing in these helpers touches the navigator.

**Fixture states (unit tests; 12 named F1-F12, plus the other rules)**
- F1 empty mouse item: the four moves give None.
- F2 helmet over armor slot (context 8, slot 0): armor move, no equip move.
- F3 armor and dye both highlighted: armor first; dye alone when no armor matches.
- F4 accessory over misc equip (contexts 18 and 17): loop order.
- F5 dye over misc dye (33).
- F6 display doll vanity slot (38, 0): the point equal to `OverridePoint` gives None, otherwise the point.
- F7 display doll grid: contexts 23, 24, 39 (j = 8) and 25 (second row).
- F8 hat rack (26, 27): context 26 first; override.
- F9 recipe selected: press selects (`sequenced_craft_current`), hold with `stackSplit` 0 refreshes to 30 and emits one kind 11
  record `[7, 0, 30 | 12 << 17]`, quick flag set.
- F10 refresh from a running split takes `stackDelay`; the facts word bits 8, 16, 25, 26 round trip.
- F11 blocked craft (carried item, locked inventory, `stackSplit` > 1): no record, no refresh.
- F12 offset past the available list returns false before any index.
- Plus: creative menu entry (chest, talk, inventory, enabled), corner wrap ids (8, 9, 20, 21, 23, 24, 1005 in their
  priority order), fancy UI page moves (both tests run), `FancyExit` cases 1-7 (menu mode, sounds, UI calls), the fancy UI
  keys (lock, revert count, the text; the submit line only when `CanSubmit`), the hair slider wrap and repeat, the colour
  slider routing (player colour vs slider setter), the luminance minimum (0 on page 252, else 0.15), the background scroll
  truncation, `hsl_to_rgb`, `NothingMoreImportantThanNPCChat`, the kind 11 word bits, `MainfocusBanner` reading
  `focusRecipe` (cs 43-50, the vanilla quirk kept).
- **Slider table (20 stick values)**, derived by hand from cs 86-91 (current 0.5, range 0..1, dead zone 0.2, sensitivity 0.5,
  k = 0.5/60): -1.0 gives -k, -0.8 -0.75k, -0.6 -0.5k, -0.5 -0.375k, -0.4 -0.25k, -0.3 -0.125k, -0.25 -0.0625k, -0.2 to 0.2
  (dead zone, boundary included) 0, 0.25 +0.0625k, 0.3 +0.125k, 0.4 +0.25k, 0.5 +0.375k, 0.6 +0.5k, 0.8 +0.75k, 0.9 +0.875k,
  1.0 +k. The vertical helper negates the stick (cs 95). Checked to 1e-6.

**Tests:** `timeout 100 cargo test --release --lib -p trs_input`: 337 passed, 0 failed, 1 ignored (307 before; 30 new).
**Build:** `cargo build --release --workspace` (from `rust/`): finished, no new warning in `trs_input`.
**C#:** not changed; `tools/build-*.sh` not run (no C# touched, no probe added in this sub-step).

**Not run:** nothing. There is no probe in this sub-step (the check is fixture unit tests, as the split row says).

**Gaps and open questions**
1. **Quick craft has no quick-craft flag in kind 11 (the user should decide).** `CraftItem(recipe, 1, quickCraft: true)`
   (cs 2228) passes `quickCraft` to `CraftLocally` and `CraftingEffects.OnCraft` (CraftingRequests.cs 119, 133-139). The kind
   11 record (`player/craft_cmd.rs`) has no bit for it: bits 27-31 are reserved and must be 0. The helper emits
   `LinkCommandOut { quick_craft: true }`, and the record itself carries no flag. Options: (a) a bit in the facts word (a
   layout change of kind 11: needs the user's OK, since the brief bars command-kind and ABI changes); (b) the quick craft
   runs as a managed craft only. Not wired until the user answers.
2. **Button for the quick craft:** `CraftItem` has no button argument; the record uses button 0 (left). Same decision as 1.
3. **Facts that come from other sub-steps:** `ItemSlot.GetGamepadPointForSlot` (9c3a) and the highlight test
   `ShouldHighlightSlotForMouseItem` (ported in `trs_ui`: `slot.rs`, `equip.rs`; `trs_input` does not depend on `trs_ui`).
   The caller fills `LinkFacts.highlighted` and `LinkFacts.slot_points` for the pairs the helpers read. 9c3a replaces the
   `slot_points` table with a function; the highlight table stays a fact.
4. **Out values to other stops:** `UiCall::CharacterCreationTryMovingCategory` (9c7a), `BestiaryTryMovingPages` (9c8a),
   `IngameFancyUiClose` and `MenuBackButtonHandle` (their owners), the virtual keyboard calls (out of 1.0: the caller
   drops them or the step that brings it back decides). The colour sliders' setters are `SliderSet` values, applied by the
   caller (their setters are not ported here).
5. **Locks and text order:** `FancyUISpecialInstructions` builds each line from the `KeyStatus` the caller gave, not from a
   status re-read after the lock. NOT checked: whether vanilla's `LockGamepadButtons` changes `KeyStatus` (the lock body
   in `PlayerInput.cs` was not read in this sub-step). If it does, the text order must be re-checked in 9c4+.
6. **The 1000-1008 slider `Func`s** are in `Load()` (cs 105 on), outside this sub-step's 1-107. The helpers they call
   (`HandleSliderHorizontal/Vertical`, `NothingMoreImportantThanNPCChat`) are here. The `Func`s come with 9c8a.
7. **`hsl_to_rgb`:** `Math.Round` ties to even (`round_ties_even`), as C#. `(byte)` casts saturate in Rust and wrap in C#;
   the values are in range (0..1 times 255), so the difference is not reachable.
8. **`MainState` protocol:** the caller must copy `main` in before every call and read it back after. A handler writes it
   in place; a missed copy-back would lose a write (the 9c4+ wiring checks this per page).
9. `ChangePoint` from a helper is applied by the page's `settle` after the handler returns (the 9c1b rule, gap 1 there).

**Vanilla differences:** none intended. The quick craft's flag and button are the open item 1-2 (no record of them in
kind 11).

**Handoff to the next sub-step (9c3a: `ItemSlot.GetGamepadPointForSlot` and the instruction helpers)**
- `LinkFacts.slot_points` is the stand-in for `GetGamepadPointForSlot`: 9c3a should provide the function, and the caller
  fills `slot_points` from it (or the helpers take the function as a trait; decide in 9c3a and say so in its status).
- The highlight table stays a caller fact (`highlighted`), filled from `trs_ui`'s `ShouldHighlightSlotForMouseItem`.
- The host: build with `LinkHost::new(nav.shortcuts.clone())`; per call set `facts`, copy `main`, run, read `out` and `main`.
- Open for the user before the quick craft is wired: item 1 (a quick-craft bit in kind 11, or no quick craft in the native
  path).

## Answer: kind 11 quick-craft bit (user, 2026-12-17)
"Add the bit": kind 11 (CRAFT) gets a quick-craft bit in its facts word, matching vanilla's `CraftItem(recipe, 1, quickCraft: true)` (UILinksInitializer.cs 2228; CraftingRequests.cs 119, 133-139). A user-approved layout change of kind 11 (no new kind, no snapshot change). Built in 9e2 (the kind 11 sender): the Rust command (`player/craft_cmd.rs`), the executor on the C# side ONLY through `tools/rewriter` (never hand-edit `server/` or `host/`), and the `CraftingRequests` mirror; the 9c2 helper's `LinkCommandOut.quick_craft` feeds it. The button stays 0 (left) as `CraftItem` has no button argument. For the parent: record this as a user-approved layout change in VALIDATION_RULES.md (I do not edit that file).

## 9c3a status (2026-12-17)

Code commit a9c1f97 (explicit paths). This status: a second commit. Scope as the split row 9c3a: `ItemSlot.cs` 2989-3119
(`GetGamepadPointForSlot`, every context), 3965-3982 (the two short `GetGamepadInstructions` overloads and `CanExecuteCommand`),
4507-4646 (`CanDoSimulatedClickAction`, `TryEnteringFastUseMode`, `TryEnteringBuildingMode`, `GetQuickCraftGamepadInstructions`,
`GetCraftSlotGamepadInstructions`), with `IsABuildingItem` (4648-4655) and `RefreshStackSplitCooldown` (1752-1762) that they call.
No vanilla change, no snapshot, no input bit, no CALL op, no command kind, no dependency (std and workspace crates only).
`pristine/` not edited. FNA not read (not needed). No C# touched, so `tools/build-*.sh` not run.

**Files**
- `rust/crates/trs_input/src/item_slot_gamepad.rs` (new, about 900 lines with tests): `SlotItem` (the `Item` fields the helpers
  read; default is vanilla's air item), `is_a_building_item`, `SlotPointFacts`, `gamepad_point_for_slot`, `slot_points_for`,
  `gamepad_instructions_context`, `gamepad_instructions_ref`, `SlotEnv`, `SlotHost` (trait), `SlotEffect`,
  `can_do_simulated_click_action`, `try_entering_fast_use_mode`, `try_entering_building_mode`,
  `get_quick_craft_gamepad_instructions`, `get_craft_slot_gamepad_instructions`.
- `rust/crates/trs_input/src/lib.rs`: one module line and a doc paragraph.
- Generated ids: none new. All points come from `gamepad_ids_gen::point` (ARMOR0, DYE_ARMOR0, EQUIPS0-4, DYE_EQUIPS0,
  CHEST0, NPC_SHOP0, TRASH_ITEM, REFORGE_SLOT, CRAFTS_SMALL, CRAFTS_BIG, BANNER_CLAIMING_BIG/SMALL, DISPLAY_DOLL0, HAT_RACK0,
  FANCY_UI0, CREATIVE_RESEARCH_ITEM0, NEW_CRAFTING_UI_*). The few C# literals that are a base plus an offset (5109, 5118,
  5002, 1500+n+1) are written as `base + offset` with the C# line cited.

**Design (what the callers and 9c2 use)**
- `gamepad_point_for_slot(facts: &SlotPointFacts, array: SlotArray, context, slot) -> i32`. Deviation from the brief's
  `(context, slot)`: contexts 12 and 33 test the identity of `inv` (`inv == localPlayer.dye`, `inv == localPlayer.miscDyes`,
  cs 3005 and 3064), so the caller gives the array as the existing `SlotArray` (9c2's enum). `SlotPointFacts` holds
  `demon_heart_shown` (`CanDemonHeartAccessoryBeShown`), `starting_row_for_drawing` (`ChestUI.StartingRowForDrawing`),
  `new_crafting_ui_visible`, `current_point` (`UILinkPointNavigator.CurrentPoint`) and `&Shortcuts` (the navigator's
  `Shortcuts`, the same struct 9c1b and 9c2 use). Returns -1 for a context with no point, as the C# does.
- `slot_points_for(facts, &[(SlotArray, context, slot)]) -> HashMap<..>` builds exactly the table `LinkFacts.slot_points`
  of 9c2 reads. **9c2 is not rewired** (the brief allows a note): the caller fills `slot_points` with this function. Nothing in
  `links_initializer.rs` changed.
- The short overloads: `gamepad_instructions_context(single, context, array_overload)` runs the array overload on the static
  single-item array without copy in or out (cs 3965-3968); `gamepad_instructions_ref(item, context, single, array_overload)`
  copies in, runs, copies back (cs 3970-3977). `array_overload` is the 9c3b function `GetGamepadInstructions(Item[], context)`,
  passed as a closure until 9c3b exists. `CanExecuteCommand` is `SlotEnv::can_execute_command()` (the flag
  `PlayerInput.AllowExecutionOfGamepadInstructions`, default true, PlayerInput.cs 339).
- `SlotHost` (trait, implemented by the caller on the real items) holds the three operations that change or read the mouse
  item through item code: `mouse_item()`, `swap_equip_mouse_item()` (`ItemSlot.SwapEquip(ref Main.mouseItem)`),
  `quick_transfer_mouse_item_if_room()` (the `ItemSpace(...).CanTakeItemToPersonalInventory` check and `GetItem`, cs 4636-4638),
  and `item_can_stack(a, b)` (`Item.CanStack`). `mouse_item()` is read again after the swap, as vanilla's second grapple
  test (cs 4639) reads the swapped item.
- `SlotEffect` (out values, in vanilla's order): `CraftQuick { recipe }` (`CraftingRequests.CraftItem(recipe, 1, quickCraft:
  true)`, the 9e2 kind 11 quick-craft bit approved 2026-12-17), `LockGamepadButtons("Grapple")` (cs 4641, applied by the
  caller with `player_input_profiles::lock_gamepad_buttons`), `TryRevertingToMouseMode` (cs 4642).
- Fast use and building mode reuse 9a4a: `try_entering_fast_use_mode` calls `fast_use_memory.try_start_for_mouse` or
  `try_start_for_item_slot` (the bodies of `PlayerInput.TryEnteringFastUseModeFor*`, PlayerInput.cs 638-646);
  `try_entering_building_mode` calls `InputState::enter_building_mode` (PlayerInput.cs 653-668). The text is `build_command`
  of 9a6 with the gamepad UI's `QuickMount` binding.
- `SlotEnv` scalars: `steam_deck_is_used` (false, D3), `navigator_in_use`, `in_guide_craft_menu`, `focus_recipe` (the recipe
  index of `Main.recipe[Main.availableRecipe[Main.focusRecipe]]`), `recipe_create_item`, `recipe_can_take_to_personal`,
  `has_locked_inventory`, `stack_split` and `stack_delay` (in/out), `quick_craft_stack_split` (out), `sequenced_craft_current`
  (in/out, the 9c2 field's value).

**Tests (`timeout 100 cargo test --release --lib -p trs_input`: 365 passed, 0 failed, 1 ignored; 337 before, 28 new)**
- `point_table_for_every_context_and_60_slots`: 36 contexts (7, 22, 35 excepted, below) x 5 arrays x 60 slots x demon heart
  shown or hidden x starting row 0 or 2; the expected value is a per-context function with the C# line cited in the test.
  `unknown_contexts_give_minus_one`; `demon_heart_column_moves_to_eight_only_when_hidden`; `array_identity_gates_dye_contexts`.
- `craft_contexts_follow_the_shortcuts_with_their_overrides` (context 22 small over big, context 35 big over small, both -1);
  `context_7_and_the_new_crafting_ui_and_the_highlight` (1500 or 20020, material index, the highlighted fancy UI slot gives
  `CurrentPoint` for every slot of contexts 29, 34, 41); `chest_rows_subtract_the_starting_row`;
  `slot_points_table_matches_the_function`; `point_constants_are_the_vanilla_values`.
- `short_overloads_delegate_with_the_static_slot_array`; `can_execute_command_is_the_allow_flag`;
  `simulated_click_action_depends_on_the_steam_deck_only` (the four cases of cs 4509-4513).
- Quick craft: `quick_craft_pressed_with_empty_split_starts_a_craft_and_the_split`;
  `quick_craft_held_with_a_split_running_does_nothing_but_the_text`;
  `quick_craft_held_at_one_refreshes_to_stack_delay_and_needs_the_sequence`;
  `quick_craft_compares_with_the_focus_recipe_not_the_parameter`; `quick_craft_is_none_when_the_mouse_holds_an_item_or_no_room`.
- Craft slot strings: `craft_slot_is_empty_in_the_guide_menu`; `craft_slot_with_an_empty_mouse_shows_the_two_mouse_buttons`
  (`<A>/<B>: T(LegacyMisc.72)` then the grapple text); `craft_slot_equip_swap_on_grapple_press_with_one_item` (the swap, the
  lock and the revert, then the mouse line on the swapped item); `craft_slot_stacking_line_needs_prefixes_stack_and_room`.
- Fast use and building: `fast_use_from_the_mouse_item_arms_the_memory_on_press`;
  `fast_use_from_an_inventory_slot_only_in_context_zero_with_an_empty_mouse`; `fast_use_without_a_press_shows_the_text_only`;
  `building_item_text_follows_the_three_rules_and_press_enters_the_mode` (LegacyMisc 60, 61, 63; PlaySound 10);
  `building_mode_is_not_entered_without_a_press_or_for_a_non_building_item`; `building_item_predicate_needs_stack_style_and_use_time`;
  `mouse_item_wins_over_the_slot_for_the_building_text`.
- Strings in the tests use a fake lookup (`T(key)` for text, `<key>` for a glyph), so the expected strings are the `build_command`
  shape (`<glyph>: text   `), not vanilla's localized text.

**Build:** `cargo build --release --workspace` (from `rust/`): finished, no error. `python3 tools/gen-gamepad-ids.py --check`: up
to date (no generated file changed). `trs_input` lib test warning `handle_pressing_threedS_selects_then_cycles_off` (snake case)
is older than this sub-step and is not from `item_slot_gamepad.rs`.

**Not run**
- No vanilla dump of `GetGamepadPointForSlot` (the brief's check "equals a vanilla dump" is owed at 9f1, as the T3 extension:
  the `UiLinkProbe` gets a point-table mode that calls the function for the 60 slots and every context). Not written here
  either: no C# probe was added, so there is nothing to build.
- No pristine-parse test of the switch: the expected values are per-context functions with the cited C# lines (the brief allowed
  hand-derived rows). A parser of `case N:` blocks would need the conditions read too; not built.
- No probe, oracle, sweep or play test (compile-only rule, memory "port now, validate later").

**Gaps and open questions**
1. 9c2 is not rewired: `LinkFacts.slot_points` is still filled by the caller. The wiring is `slot_points_for(...)` at the caller.
   The helpers in `links_initializer.rs` were not changed (the note allowed it).
2. The `SlotEnv` and `InputEnv` both describe the mouse item and the inventory slot. The caller must keep `InputEnv.mouse_item`
   and `local_player.inventory[slot]` equal to the `SlotItem`s passed in, or the fast use and building functions see two
   different items. Checked by test only in the fixture case.
3. `CanBeQuickUsed` (Item.cs 410-~430, reads `ItemID.Sets.CanBeQuickusedOnGamepad` and the item's heal and use fields),
   `CanBeEquipped` (Item.cs 1160), `CanHavePrefixes` (Item.cs 494) and `Item.CanStack` are the caller's values here, not ported.
   They belong with the item port (9e/9f), not this sub-step.
4. `SwapEquip` and `GetItem(..., QuickTransferFromSlot)` are behind `SlotHost`; the caller implements them with vanilla's item code.
5. The lock (`LockGamepadButtons("Grapple")`) is returned as an effect: the caller applies it after the call. Nothing later in
   the same call reads it, so the order is safe.

**Vanilla differences:** none intended. The Steam Deck condition of `CanDoSimulatedClickAction` is kept but its flag is false
(D3), so the result is always true in 1.0.

**Handoff to the next sub-step (9c3b: `GetGamepadInstructions(Item[], context, slot)`, cs 3983-4506)**
- The array overload's `Item` fields: use `SlotItem` (this file) for the item facts, add the fields the array overload reads
  in 9c3b's own struct if they are not here (the instruction rules read `ItemID.Sets` and the `Main` mode values).
- The short overloads already call the array overload through the closure of `gamepad_instructions_context` /
  `gamepad_instructions_ref`: 9c3b's function plugs in there.
- The craft-slot helper (`get_craft_slot_gamepad_instructions`) is what the craft context of 9c3b calls for context 22/35/7
  (the C# array overload calls it from its craft branch; check the call sites in cs 3983-4506 when 9c3b starts).
- Before 9c3b: decide where `SlotHost` is implemented (the caller's item code). 9c3b takes the same `SlotHost` for any swap.
- Owed at 9f1: the vanilla dump of `GetGamepadPointForSlot` (T3 extension) and the 30 instruction fixtures of 9c3b.

## 9c3b status (2026-12-17)

Code commit dfa2483 (explicit paths). This status: a second commit. Scope as the split row 9c3b: `ItemSlot.cs` 3983-4505
(`GetGamepadInstructions(Item[], context, slot)`, every context), with the two short overloads 3965-3977 that call it.
No vanilla change, no snapshot, no input bit, no CALL op, no command kind, no dependency (std and workspace crates only).
`pristine/` not edited. No C# touched, so `tools/build-*.sh` not run. FNA not read (not needed).

**Files**
- `rust/crates/trs_input/src/item_slot_instructions.rs` (new, about 1,270 lines with tests; over the brief's 1,500-line
  threshold only with the tests, so split out from `item_slot_gamepad.rs`, which is now about 1,020 lines): the trait
  `ItemInstructionHost`, `can_loadout_share_at`, `can_quick_drop_at`, `get_gamepad_instructions` (the array overload),
  `gamepad_instructions_context` and `gamepad_instructions_ref` (the short overloads), 30 fixtures and 2 extra tests.
- `rust/crates/trs_input/src/item_slot_gamepad.rs`: `SlotItem` gains `dye`, `material`, `openable_bag`, `has_item_swap`;
  `SlotEnv` gains `crafting_grid_classic`; `binding` is `pub(crate)`. The 9c3a closure-based short overloads and their
  test are removed (replaced by the host versions above).
- `rust/crates/trs_input/src/lib.rs`: the module line and a doc paragraph.

**The closure stand-in is replaced.** 9c3a's `gamepad_instructions_context` and `gamepad_instructions_ref` took the array
overload as a closure. They now call `get_gamepad_instructions` directly, so no closure remains in the path.

**Caller inputs and outputs**
- `get_gamepad_instructions(host, env: &mut SlotEnv, state: &mut InputState, input_env: &mut InputEnv, array: SlotArray,
  context, slot, triggers, kc, lookup, out: &mut Vec<SlotEffect>) -> String`. Returns the text. The locks and reverts are
  pushed to `out` in vanilla's order (`LockGamepadButtons(name)` then `TryRevertingToMouseMode`). `state` and `input_env`
  are used only by the fast-use and building entries (cs 4500-4503).
- `ItemInstructionHost: SlotHost` (the caller implements it on the real items and player): reads `slot_item(array, slot)`,
  `single_item`, `hide_visible_accessory(slot)`, `hide_misc(slot)`, `enabled_super_cart`, `chest`, `current_nav_page`,
  `any_available_banners`, `mouse_can_take_to_personal`, `is_client`, `alternate_click_action(array, context, slot)`;
  actions `change_dpad_radial_binding`, `try_open_container`, `try_item_swap`, `swap_equip_slot(array, context, slot)`,
  `toggle_favorited`, `toggle_loadout_share`, `toggle_hide_visible_accessory`, `toggle_hide_misc`, `toggle_pet`,
  `toggle_light`, `toggle_super_cart`, `clear_mouse_left_release`, `play_sound_12`, `send_player_info`,
  `drop_selected_item`, `return_mouse_item_to_inventory`, `new_crafting_close_to_inventory`,
  `new_crafting_toggle_in_inventory`, `change_nav_page`, `try_change_pips_page`, `set_shift_forced_on`,
  `simulated_left_click(array, context, slot, cursor_override)`; the static array `set_single_item`.
- The static single-item array (`singleSlotArray`) is `SlotArray::Null`, slot 0. The host keeps that item in
  `set_single_item`/`single_item` and `slot_item(Null, 0)` returns it. `Null` is never `player.dye` or `miscDyes`, so the
  dye identity tests (cs 4260, 4264) are false for the short overloads, as in vanilla.
- Item predicates are `SlotItem` fields the caller fills: `item_type`, `stack`, `max_stack`, `damage`, `ammo`,
  `use_style`, `use_time`, `create_tile`, `create_wall`, `can_be_quick_used`, `can_be_equipped`, `can_have_prefixes`,
  `dye`, `material`, `openable_bag` (`ItemID.Sets.OpenableBag`), `has_item_swap` (`ItemID.Sets.HasItemSwap`).
- Texts through `InstructionLookup::text`: `Lang.misc[n]` is `"LegacyMisc.n"`, `Lang.inter[121]` is `"LegacyInterface.121"`,
  `Language.GetTextValue` keys are the keys themselves (`UI.ActionOpen`, `UI.LoadoutShare`, `GameUI.CraftingWindow`, ...).

**Client-kept structs:** none new. `SlotEnv` and `SlotItem` are per-call snapshots (see 9c3a).

**Tests (`timeout 100 cargo test --release --lib -p trs_input`: 396 passed, 0 failed, 1 ignored)**
- 364 from before (the 9c3a short-overload test is replaced by `extra_ref_overload_copies_in_and_back` below), plus 32 new:
  30 fixtures (`fixture_01` .. `fixture_30`) and 2 extras (`extra_ctx41_classic_grid_pressed_closes_and_changes_page`,
  `extra_ref_overload_copies_in_and_back`).
- The fixtures cover: contexts 0, 1, 2, 3, 4, 5, 6, 7 (through the flag paths), 8, 10, 12, 15, 17, 18, 19, 22, 32, 33, and
  the default arm (fixture 01 and the shift flags); item classes: empty slot, weapon, armour, consumable (stack 5),
  same-type consumable in the mouse, openable bag, item-swap item, dye (in the dye arrays), accessory, pet and light (misc
  slots), shop items (buy, buy more, sell), trash, prefix item, crafting window with banners, super cart. Presses: Grapple,
  SmartSelect, SmartCursor where a fixture needs one.
- Expected strings are hand-derived. Each fixture's comment cites the C# lines. The English texts are from
  `terraria-reference/decompiled/Terraria.Localization.Content.en-US.Legacy.json` (LegacyMisc 54, 55, 65, 67, 74, 76,
  77, 78, 83, 90, 91, 92; LegacyInterface 121) and `Terraria.Localization.Content.en-US.json` (UI.ActionOpen, ActionChangeType,
  LoadoutShare, Enable/DisableSuperCart, CyclePipsToBanners, CyclePipsToCrafting; GameUI.BannersWindow, CraftingWindow,
  CraftingWindowClassic). Both files have trailing commas, so they were read with a comma-tolerant parse. The glyph of a
  binding is `[name]` in the fixtures (the key name), not a real glyph: the fixture's `En` lookup panics on any other key.
- The host in the tests (`Fake`) logs each action in order, so the fixtures also check the action order and the reads
  after an action (fixture 03: the swap makes the mouse non-air, so Drop Item shows).

**Build:** `cargo build --release --workspace` (from `rust/`): Finished, no error. `trs_input` lib test warning is the old
`lock_on.rs` snake-case name (not this sub-step).

**Not run**
- No vanilla dump of the 30 fixtures, no probe, no oracle, no play test (compile-only rule). The probe that calls
  `GetGamepadInstructions` for each fixture state (vanilla side, `UiLinkProbe` style, with the item and player fixture) is
  owed at 9f1 with the T3 point-table dump of 9c3a. Nothing was written for it here.
- The fixtures were not compared with the C# by a parser: the expected strings are hand-derived (the brief allows it).

**Gaps and open questions**
1. The host operations `TryOpenContainer`, `TryItemSwap`, `SwapEquip(inv, context, slot)`, `ToggleFavorited`,
   `ToggleLoadoutShare`, `DropSelectedItem`, `GetItem(..., ReturnItemShowAsNew)`, `GetAlternateClickAction` (its table is
   outside cs 3983-4505) and `LeftClick` are the caller's (vanilla code). The Rust side names them and calls them in
   vanilla's order. Their bodies are not ported here; the caller's versions must match vanilla.
2. `ItemSlot.cs` 4455-4456 and 4470 (the banners and pips cases) and the crafting case do not revert to mouse mode, so the
   effects list has no revert there (kept as vanilla; cs 4423-4473).
3. `Main.mouseLeftRelease = false` is in the empty-slot branch of contexts 16-20 only (cs 4226); kept.
4. The fast-use and building entries (9c3a) read `input_env.local_player.inventory` and `input_env.mouse_item` through
   the `ItemFacts` in `InputEnv`, and `SlotItem` here. The caller must keep the two in step (9c3a gap 2). The fixtures
   do not press QuickMount, so `input_env` is `InputEnv::default()` there.
5. The C# null checks (`inv == null`, `inv[slot] == null`, `Main.mouseItem == null`, cs 3987) are not ported: the Rust
   items are never null.
6. `SlotEffect` order: the locks and reverts are applied by the caller after the call. Nothing later in the same call
   reads the lock state or the revert, so the order is safe (9c3a gap 5, the same argument).

**Vanilla differences:** none intended. The short overloads run the array overload on the static array with no dye
identity (as vanilla does).

**Handoff to the next sub-step**
- The next in build order after 9c3b is 9b1 (`trs_platform`, the SDL3 glue). Nothing in 9b1 depends on this sub-step.
- 8e1k (`DrawGamepadInstructions`) and the item UI call `get_gamepad_instructions` or the short overloads. The caller
  implements `ItemInstructionHost` (on `Main.mouseItem`, `player.inventory`, `player.dye`, `player.miscDyes`, the player
  flags, `NewCraftingUI`, `Main.bannerUI`, `UILinkPointNavigator`) and the `InstructionLookup` of 9a6.
- Owed at 9f1: the 30 vanilla fixture strings (the `UiLinkProbe`-style dump of `GetGamepadInstructions` for each fixture
  state) and the T3 point-table dump of 9c3a.

## 9b1 status (2026-12-17)

Code commit 29b993c (explicit paths). This status: a second commit. Scope as the split table's row 9b1 (not split), with the
"Answers after the FNA read" applied: SDL3; keys by keycode, no scancode fallback, unmapped = 0 (the caller gives `Keys::None`);
no keyboard layout hint; focus loss does NOT release keys. No vanilla change, no snapshot, no new input bit, no CALL op, no
command kind, no new dependency (`sdl3` 0.20 is already the crate's binding; no new edge in the dependency graph).

**Dependency edge (decided by the brief's rule, no new edge needed).** `trs_platform` does not depend on `trs_input` and does not
get the edge: `keys_from_sdl_keycode` (9a2) stays in `trs_input`. The collector reports SDL keycodes as numbers and the caller
(`trs_client`, from 9b2 on) maps them with `trs_input::xna::keys_from_sdl_keycode` and drops the 0 entries. No `RawInput` is built
inside `trs_platform`: it produces `PlatformInput`, a plain struct of the same data.

**Files**
- `rust/crates/trs_platform/src/lib.rs` (edited):
  - `Event::Key { scancode, keycode, pressed, repeat }`: `keycode` is the SDL keycode (`SDLK_*`), `scancode` the SDL scancode;
    either is 0 when SDL gives none. A key event is now always sent (before, a key without a scancode was dropped).
  - `Event::Text { utf8: String }` (committed text). `Event` is no longer `Copy` (the `String`); the client compiles unchanged.
  - `translate_input(&sdl3::event::Event) -> Option<Event>`: one function for keys, text, mouse buttons, motion and wheel; `poll_events`
    calls it first. The tests call it without a window.
  - `Platform::start_text_input`, `stop_text_input`, `text_input_active`; `clipboard_text() -> String` (empty when none or
    unreadable, like XNA's `GetText`); `set_clipboard_text(&str) -> Result<()>`.
  - `new` hides the OS cursor (`sdl.mouse().show_cursor(false)`): vanilla draws its own.
  - `create(.., vulkan: bool)`: `new` is `create(.., true)`; the test uses `false` because the SDL dummy driver has no Vulkan.
  - `_video` renamed `video` (the text input and clipboard need it).
- `rust/crates/trs_platform/src/input.rs` (new): `WHEEL_DELTA` (120.0), `PlatformMouse { x, y, scroll_wheel_value, buttons: [bool; 5] }`
  (buttons in XNA order: Left, Right, Middle, XButton1, XButton2), `PlatformInput { keycodes, mouse, text, focused }`,
  `RawInputCollector` with `new`, `default`, `push(&Event)`, `snapshot() -> PlatformInput`. 9 tests.

**Rules the collector keeps (FNA's, from `fna_facts.md`):**
- Keys: a key down adds the keycode (press order); a repeat changes nothing; a key up removes it. Focus loss does not release keys;
  a key released while the window is unfocused stays in the list until its up event arrives (see Gaps 2).
- Keys with keycode 0 are told apart by scancode (so two unmapped keys held together do not collide).
- Wheel: each `dy` adds `dy * 120.0` to a float; `scroll_wheel_value` is that float truncated (`as i32`, toward zero). Fractions
  stay until they add up (test: 0.0625 steps give 7, 15, 22, 30).
- Mouse position: window points as SDL reports them (the coordinates XNA's `Mouse.GetState` uses). The caller sets `RawMouseScale`
  as vanilla does (`Main.cs` 67827: drawable size over client size); the position is truncated to i32 like the C# cast.
- Text: committed UTF-8 since the last snapshot; `snapshot` takes it (reported once).
- `focused`: true at start, false after `FocusLost`, true after `FocusGained`.

**Tests and checks run**
- `cargo build --release --workspace` (from `rust/`): Finished, exit 0; no warning from `trs_platform` (the other warnings are the
  existing ones in `terraria_rs`, `trs_ui` and `trs_client`).
- `timeout 100 cargo test --release --lib -p trs_platform`: 17 passed, 0 failed, 0 ignored, no skip message:
  - `input::tests` (9, pure): press and release order; repeat; focus loss keeps a key down and the later up releases it; unmapped
    keys by scancode; wheel integer notches (120, 240 steps and back); wheel fraction (7, 15, 22, 30); mouse position and button order;
    text reported once with `é` and `中`; a new collector is focused and empty.
  - `tests` (4, pure translation of constructed `sdl3` events): key classes with the SDL3 header values (letters `0x61`/4, digit
    `0x31`/30, arrows `0x40000050`/80, `LShift` `0x400000E1`/225, `F1` `0x4000003A`/58, keypad 1 `0x40000059`/89, Enter `0x0D`/40),
    down and up; the repeat flag; an unknown keycode gives 0 with the scancode kept; text with a multi-byte string, the wheel
    (`dy` -0.5), a mouse button (X1) and `Quit` (not translated).
  - `tests::events_round_trip_through_sdl_on_the_dummy_driver` (1, serial, `SDL_VIDEODRIVER=dummy` set inside the test): SDL init and
    video on the dummy driver; a `KeyDown` pushed with `push_event` comes back through the event pump and translates to the right
    keycode and scancode; then a `Platform` window (non-Vulkan, no real window beyond the dummy driver): clipboard round trip with
    `héllo 中`; `start_text_input` makes `text_input_active()` true and `stop_text_input` false; an F1 pushed through SDL comes out of
    `Platform::poll_events`. Skips with a message only when SDL cannot init or make the window (it did not skip here).
- No audio or gamepad device is opened by the tests.

**Not run**
- T2 (the FNA behaviour probe) is not run here and is owed at 9f1 (the user's checkpoint): the focus-loss, wheel and key-table
  behaviour of this collector is checked against FNA's source read only (`fna_facts.md`), not against a measured FNA run.
- Nothing else: no probe, oracle run or hash check was written for this sub-step (the input probe is 9f1's).

**Gaps and open questions**
1. `TextInput` cannot be sent through `SDL_PushEvent` (SDL answers "Cannot push unsupported event type"). Text is covered by the
   translator test (`text_and_wheel_and_mouse_translate`) and the collector test, not by an SDL round trip. A real text round trip
   needs a window with text input started and an injected IME/keyboard event; not available on the dummy driver.
2. Stuck keys (decision needed at 9f1 with T2): SDL does not deliver keyboard events to an unfocused window. A key released while the
   window is unfocused stays in the collector's held list until a key event for it arrives, which for vanilla means it stays "held"
   after the focus returns (until the key is pressed and released again). FNA has the same rule (source read: focus loss sets
   `IsActive` only), so "match vanilla" keeps it; T2 must measure what SDL3 sends on focus regain before this is called a match.
   If the user wants keys cleared on regain, that is a difference to announce.
3. Initial mouse position is (0, 0) until the first motion or button event. The SDL mouse state is not read at start (no
   `SDL_GetMouseState` call), so a mouse resting over the window at start is not reported until it moves.
4. The wheel uses SDL3's float `y` (as FNA does), not `integer_y`. Smooth wheels send fractions, so the scroll amount on such a
   wheel differs from FNA's rounding on the same hardware: the announced difference in plan 71 "Expected engine-design differences"
   (scroll wheel units). This is now the only input difference from this sub-step; not yet announced to the user beyond this status.
5. `Key` events with no scancode used to be dropped; they are now sent with scancode 0. The client's own key handler (`trs_client`
   `main.rs` 225-230) matches specific scancodes and is unaffected.

**Client-kept structs:** `RawInputCollector` (one per client, per tick state; not in the snapshot). `PlatformInput` is a per-tick value.

**Vanilla differences:** none in code. The smooth-wheel fraction (gap 4) and the stuck-key rule (gap 2, pending T2) are the two
candidates; both are recorded for the user, not decided here.

**Handoff to 9b2 (text editing and window hotkeys) and 9f1 (checkpoint):**
- The caller (`trs_client`, from 9b2) owns the loop: `poll_events` into a `Vec<Event>`, `RawInputCollector::push` each event,
  `snapshot()` once per tick, the keycodes mapped with `trs_input::xna::keys_from_sdl_keycode` (drop `Keys::None`), `RawMouseScale`
  set from the drawable size over the window size, and `mouse.buttons` / `scroll_wheel_value` copied into `trs_input::MouseState`.
- Text boxes: call `start_text_input()` when a box gets focus (`WritingText`) and `stop_text_input()` when it loses it. `Event::Text`
  feeds `GetInputText`; the clipboard for Ctrl+V/C/X uses `clipboard_text()` / `set_clipboard_text()`.
- The T2 comparison (SDL keycodes, wheel units, the focus-regain behaviour in gap 2) is the 9f1 check.

## 9b2 status (2026-12-17)

Code commit 128af6c (explicit paths). This status: a second commit. Scope as the split table's row 9b2 (not split), with two
changes from the row, both forced by the code that exists: (1) the chat toggle (`DoUpdate_Enter_ToggleChat`, 18463-18497) and the
chat key part (`DoUpdate_HandleChat`, 18498-18571) are NOT in `trs_input`: trs_ui `chat_input.rs` (8e2j) already holds those rules,
with the `GetInputText` closure, and a second copy would drift; (2) the `DoUpdate_HandleInput` read (Main.cs 18584, host 18754) is
routed through `input-raw` as the answer asked. No vanilla change in code, no snapshot, no command kind, no CALL op, no new
dependency, no new input bit.

**Files**
- `rust/crates/trs_input/src/text_input.rs` (new): `GetInputText` (`TextInputState::get_input_text`), `on_key_char` (the char
  listener), `clr_input` (`clrInput`), `trim_user_string` / `trim_last_character` (UTF-16, surrogate rule), `pressing_shift` /
  `pressing_control` / `pressing_alt`, `TextCall`, `TextEdit`, the traits `Clipboard` and `SnippetParser`. 7 tests.
- `rust/crates/trs_input/src/window_hotkeys.rs` (new): `alt_enter_toggle_fullscreen` (18587-18603), `f11_toggle_ui` (18604-18627),
  `f10_toggle_fps` (18694-18716), `update_view_zoom_keys` (16986-16997), `HotkeyEvent`, `HotkeyRelease`, `HotkeyGates`. 5 tests.
- `rust/crates/trs_input/src/lib.rs` (module lines and doc).
- `tools/rewriter/Rewriter.cs` (edited): `input-raw` also routes `Main.DoUpdate_HandleInput` (1 read); the sites of one file are now
  collected and replaced in one pass (the old loop would have overwritten the first hook); a file whose hooks are already present is
  reported as "already present" instead of refused (the count is taken from the `global::...InputRaw.` names).
- `reports/rewriter-bin/` rebuilt by `tools/rewriter/build.sh` (gitignored): exit 0, errors=0.

**Caller inputs and outputs**
- `on_key_char(c)`: the platform's text events, one call per char, before `get_input_text` in the same tick (vanilla's IME listener,
  Main.cs 10769-10777). Only while text input is on (9b1 `start_text_input`).
- `get_input_text(&TextCall, old: &[u16], &mut dyn Clipboard, &dyn SnippetParser) -> Option<TextEdit>`. `TextCall`: `allow_input_processing`
  (FocusHelper, FocusHelper.cs 111), `allow_multi_line`, `is_windows` (Platform.IsWindows; false on Linux, so Escape sets the flag, Main.cs
  20263), `device_keys` (`Keyboard.GetState().GetPressedKeys()` at the end of the call, Main.cs 20313-20314), `composition_string` (empty,
  D4). `None` where vanilla returns `oldString` before touching anything (Main.cs 20216-20218): the flags and the char buffer are kept.
- `TextEdit { text: Vec<u16>, enter, escape, composing }`: the same four fields as trs_ui `chat_input::TextEdit`. The caller maps the chat
  closure `get_input_text(&[u16]) -> Option<TextEdit>` with the same `None` rule.
- `Clipboard` (caller implements): `value()`, `multi_line_value()`, `set_value()`. `SnippetParser::delete_whole_units(text)`: the
  `TextOriginal` length in UTF-16 units of the last snippet when it is `DeleteWhole` (trs_ui `chat::parse_message`).
- `alt_enter_toggle_fullscreen(&mut HotkeyRelease, key_state, out)`, `f11_toggle_ui(...)`, `f10_toggle_fps(&mut HotkeyRelease,
  &HotkeyGates, key_state, out)`: `key_state` is `InputEnv::key_state` (the focus-gated read of the previous tick, which vanilla's
  hotkeys see because they run before `DoUpdate_HandleInput`, Main.cs 17346-17352). `update_view_zoom_keys(target, &triggers.current,
  in_fancy_ui) -> f32`: the caller stores the new `GameZoomTarget`.
- `HotkeyEvent`: `PlaySound(id)` (12 for F10 and F11; the caller plays it), `ToggleFullscreen` (caller runs `Main.ToggleFullScreen`),
  `ToggleUi` (caller flips `hideUI`), `ToggleFps` (caller flips `showFrameRate`), `ClearChatRelease` (caller clears trs_ui's
  `ChatInputState.chat_release`, Main.cs 18594). The order is vanilla's order inside each function.

**Client-kept structs** (per process, not in the snapshot): `TextInputState` (Main's `inputText`, `oldInputText`, the char buffer,
`inputTextEnter`, `inputTextEscape`, `imeCompositionActive`, `backSpaceRate`, `backSpaceCount`; initial values as the C# statics: rate 0,
count 0, the first call sets 7 and 15) and `HotkeyRelease` (`toggleFullscreen`, `releaseUI`, `frameRelease`, all false at start).

**Tests and checks run**
- `cargo build --release --workspace` (from `rust/`): Finished, exit 0; no warning from `trs_input`.
- `timeout 100 cargo test --release --lib -p trs_input`: 408 passed, 0 failed, 1 ignored (`write_rust_dumps`); 12 are new in this
  sub-step. The count is higher than the 222 recorded at 9a6; I did not check which sub-steps added the difference (this sub-step's 12
  are named `text_input::tests::*` and `window_hotkeys::tests::*`).
- `script_typing_paste_undo_clear_and_multibyte`: 28 calls and about 40 key and char events. Each expected string is derived by hand from
  the C# (the edge rule: `inputText` holds the keys read at the end of the previous call, so a key edge is processed one call later, except
  Back, which is read and processed in one call, Main.cs 20291 after 20313). Covers: typing, a multi-byte char (U+4E2D, U+00E9), Back, Shift+Delete
  (cut to the clipboard), Ctrl+V paste of the clipboard, Ctrl+X cut, Ctrl+Z clear, Enter (char 13), Escape (char 27), and the ignored controls
  8, 9, 127 (Main.cs 20283).
- `held_back_repeats_on_the_c_timeline`: the held Back fires on calls 1, 17, 23, 29 (C#: count 15 then decrements; rate 7 - 0.05n with
  `Math.Round` to even; fires at count <= 0, Main.cs 20293-20303). Hand-computed in the test's comment.
- `tag_is_removed_whole_by_backspace` (a `[i:5]` tag goes whole, Main.cs 20311-20312), `no_focus_leaves_state_and_buffer_alone` (Main.cs
  20216-20218), `buffer_keeps_the_first_hundred_chars` (Main.cs 10771, 714-716), `trim_does_not_split_a_surrogate_pair` (Utils.cs 3010-3026),
  `paste_multi_line_uses_the_multi_line_value` (Main.cs 20321).
- `alt_enter_needs_a_release_and_does_not_repeat`, `alt_enter_needs_alt_and_accepts_right_alt`, `f11_toggles_on_each_press_after_a_release`,
  `f10_is_blocked_by_the_chat_sign_and_chest`, `view_zoom_steps_clamp_and_respect_the_fancy_ui` (16986-16997: 0.02 steps, clamp 1..2).
- No probe was written or run for this sub-step (the vanilla side is T1 at 9f1, see below). No oracle, sweep or hash check.

**Not run**
- The vanilla comparison of `GetInputText` (T1 extension: the output string per call over the 40-event script, clipboard stubbed in both)
  and of the hotkey toggles: written as unit tests with hand-derived expectations only. The vanilla dump is owed at the 9f1 checkpoint,
  with `InputProbe.cs` (not compiled; see 9a0a).
- The rewriter idempotency copy test (apply, apply, dry run on scratch copies): NOT run. The new "already present" branch is checked by
  reading only; the dry runs show it does not fire on the unrewritten trees.
- `input-raw --apply`: not run, on no tree.
- The server and host C# builds: not run (no C# under `server/` or `host/` changed; the rewriter itself built with 0 errors).

**Dry runs** (no `--apply`, nothing written; `git status` on `server/` and `host/` empty afterwards):
- `dotnet reports/rewriter-bin/rewriter.exe --rsp build-server/refs.rsp --mode input-raw`: PlayerInput.cs 6 hooks; Main.cs GetInputText,
  DoUpdate_HandleInput 2 hooks; "would apply: 8 hook(s) in 2 file(s)".
- `--rsp build-host/refs.rsp`: the same 8 in 2 files (host Main.cs 18754 is the `DoUpdate_HandleInput` read).

**Gaps and open questions**
1. Chat ownership (decision for the user). The chat toggle and chat keys are in trs_ui `chat_input.rs` (8e2j); this sub-step did not copy
   them. If the user wants them in `trs_input` instead, trs_ui must depend on trs_input and 8e2j is rewired (a change to built code).
   Not verified line by line here: the 8e2j rules (`chat_input.rs` 234-262 and `step`) should be compared with 18463-18571 by the
   9f1 check before the chat is wired.
2. Two copies of the `GetInputText` values. `InputEnv` (9a4a, the reset of `ResetInputsOnActiveStateChange`) writes `input_text`,
   `old_input_text` and `key_count`; `TextInputState` owns the same `Main` values. The caller must copy them after the reset (or use one of
   the two). Until the wiring (9f1 or 10a), this is a risk: a reset that is not copied leaves the text keys stale for one call.
3. `MultiLineValue` (`IClipboard`) is not in the pristine tree (platform code outside the decompile). The caller supplies it; the test uses a
   stub. What vanilla returns on each OS is unknown here (plan 71 gap 7, to measure with the 9f1 checkpoint).
4. The char buffer counts a char outside the BMP once (vanilla: two UTF-16 halves, two entries). Only the 100-entry limit can differ.
5. `dedServ` (Main.cs 20214) is not modelled: the client never runs as a dedicated server.
6. `HandleInput` (18572-18586): its keyboard read is the 9a4b `run_input_tick` (already routed through `input-raw` in the mode, now also
   for the DoUpdate read). Its `UpdateViewZoomKeys` is `update_view_zoom_keys` here; the rest (`SetZoom_Unscaled`, the navigator
   `Update`, `CacheMousePositionForZoom`, `SetZoom_MouseInWorld`) belong to 9a4b and 9c1b, and the caller calls them in vanilla's order.
7. F7, F8, F9 are not ported (D15). The Shift+F9 cycle is the settings screen's (8g).
8. `IME` composition is always empty (D4), so `composing` is false in every `TextEdit`.
9. The sound ids are events (`PlaySound(10)` for chat in trs_ui, 12 for F10/F11); the caller plays them.

**Vanilla differences:** none intended in code. Gap 4 (the astral char count) is the only one, and it only matters at 100 entries.

**Client-kept structs:** `TextInputState`, `HotkeyRelease`; `HotkeyGates` and `TextCall` are per-call values.

**Handoff to 9b3 and to the wiring (trs_client, 9f1 or 10a):**
- Per tick, in vanilla's order: the hotkeys read `InputEnv::key_state` (F10, F11, Alt+Enter, before `run_input_tick`), then
  `run_input_tick`, then `update_view_zoom_keys`, then the rest of `DoUpdate_HandleInput`, then trs_ui's chat step (which calls
  `get_input_text`), then trs_ui's Enter toggle.
- The platform side (9b1): `Event::Text` goes to `on_key_char` per char; the clipboard trait is `trs_platform::Platform::clipboard_text` /
  `set_clipboard_text`; the device keys are the keycodes mapped with `xna::keys_from_sdl_keycode` (the caller drops `Keys::None`).
- Next: 9b3 (gamepad glue). The T1 extension for 9b2 (the 40-event script, the hotkeys over the frames) is owed at 9f1.

## 9b3 status (2026-12-17)

Code commit (explicit paths). This status: a second commit. Scope as the split table's row 9b3 (not split): the SDL3
gamepad glue in `trs_platform`. No vanilla change, no snapshot, no new input bit, no CALL op, no command kind, no new
dependency, no rumble. `trs_platform` does not depend on `trs_input`: the constants and the pure functions are copies,
pinned by literal tests.

**Files**
- `rust/crates/trs_platform/src/gamepad.rs` (new, with tests): `PAD_COUNT` (4), `PlatformGamepad`
  (`connected`, `buttons_mask`, `left_stick`, `right_stick`, `triggers`), `buttons` (the XNA bit constants, copied from
  `trs_input::xna`), `SDL_BUTTON_BITS` (21 rows copied from `trs_input::xna_gen::SDL_GAMEPAD_BUTTON_BITS`), `LEFT_DEAD_ZONE`,
  `RIGHT_DEAD_ZONE`, `TRIGGER_THRESHOLD` (copies), `stick_axis_value`, `trigger_axis_value`, `independent_axis`,
  `process_stick`, `process_trigger`, `stick_and_trigger_bits`, `buttons_mask`, `has_big_button`, `pad_state` (the whole
  value computation, from plain inputs), `button_of`, `GamepadSlots` (the four slots: `new`, `on_event`, `add`, `remove`,
  `snapshot`), `read_pad`.
- `rust/crates/trs_platform/src/lib.rs` (edited): `pub mod gamepad`, `pub use gamepad::PlatformGamepad`; `Platform` gets
  `pads: Option<GamepadSlots>` (None when the gamepad subsystem fails to start); `create` sets the background hint
  (`SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS`, only when unset, as FNA's `ProgramInit`); `poll_events` passes every event to
  `GamepadSlots::on_event`; `Platform::gamepads(block_entirely, pads_usable) -> [PlatformGamepad; 4]`.
- `rust/crates/trs_input/src/fna_facts.md` (appended): the FNA slot, scaling, big-button and focus facts (read this session).

**Caller inputs and outputs**
- Input: `Platform::gamepads(block_entirely, pads_usable)`. `block_entirely` is `Main.SettingBlockGamepadsEntirely`;
  `pads_usable` is `FocusHelper.AllowInputProcessingForGamepad` (focus, or `AllowUnfocusedInputOnGamepad`). While either
  blocks, all four slots report disconnected; the devices stay open.
- Output: four `PlatformGamepad`. The caller maps each to `trs_input::raw_input::GamepadState` (same fields, `buttons` =
  `buttons_mask`) and takes the first connected one (`raw_input::first_connected`) for the `GamePadInput` of 9a5.
- `buttons_mask` includes the stick and trigger bits (FNA's `GamePadState` constructor), so it equals
  `GamepadState.buttons` as 9a5 reads it. The caller does not call `gamepad_state` again.

**Tests and checks run**
- `cargo build --release --workspace` (from `rust/`): exit 0, no error, no warning from `trs_platform`. The remaining
  warnings are dead constants in other crates, untouched.
- `timeout 100 cargo test --release --lib -p trs_platform`: 37 passed, 0 failed (before 9b3: 17; +20 new: 19 pure tests in
  `gamepad` and the one SDL test, `virtual_gamepads_through_sdl`, which ran its steps (no skip, checked with
  `--nocapture`)).
- Pure tests (no SDL): the XNA bit literal table and the stick and trigger mask (`0x7FE00000`, `2145386496`); the dead zone
  constants; axis scaling and Y inversion (including -32768 unclamped); `independent_axis` at, inside and just outside
  each dead zone and at 1; `process_stick` per axis; the trigger threshold; the double dead zone (bit edges at about
  0.4217 left, 0.4600 right, and the trigger's processed-value test); the stick direction bits and their signs; every SDL
  button class to its bit, Guide and Misc2 to Misc6 to nothing; Misc1 with and without the capability; the one
  vendor/product pair; several buttons at once; the disconnected pad; the connected pad combining everything; raw edge
  counts (7849 left, 7800 inside, 3800 and 5000 trigger).
- SDL test on a VIRTUAL gamepad (`SDL_AttachVirtualJoystick` through the `sdl3` crate, no window, no audio device, no
  physical device): 1) one pad, a nine-step script of axes and buttons (sticks at the edge counts, the trigger, two
  buttons, Misc1); each step's `PlatformGamepad` equals `pad_state` of the raw counts read back from a handle the test
  opens itself; 2) four pads fill the slots, a fifth is ignored; unplugging slot 1 clears only slot 1; the next pad
  takes slot 1; all unplugged gives all disconnected; 3) the block and focus flags give disconnected, and the devices stay
  connected after the flags clear. Skips with a message if SDL3 cannot init or the virtual joystick cannot attach; it did
  not skip here.

**Not run**
- The T2 comparison: FNA fed the same virtual joystick, `FnaProbe` (plan 71 "Tooling": owed at the 9f1 checkpoint, not
  run here). The FNA slot and scaling rules above are from the source summary, not measured.
- Nothing else: no probe, no oracle run, no game run.

**Decisions and gaps**
1. Virtual trigger axes: SDL reads a virtual trigger's raw 0 as a half press (0.5 after the trigger scaling). The test
   reads the raw counts back, so it does not assume the scale. Real pads are not affected.
2. The big-button capability is FNA's one vendor and product pair (0x045e, 0x02a0), read from the summary of
   `INTERNAL_AddInstance`, not from the file itself. The raw source was not fetched in full. T2 should confirm this pair
   on the test machine (a pad with Misc1 is needed; the user's pad may differ).
3. The FNA raw-axis divisor and the no-clamp rule are from the same summary; they are the values the table in
   `fna_facts.md` already had (7849/32768 etc.). T2 measures them.
4. Focus: the vanilla rule (block and focus flags) is applied by the caller's flags, as the brief asked. FNA does not
   disconnect on focus loss, so the difference is only in the flags, which vanilla sets. Nothing new.
5. The `SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS` hint is process-wide (SDL's hint is global). It is FNA's setting, so no
   vanilla difference; announced here for completeness.
6. The SDL test shares SDL's process state with the existing `events_round_trip_through_sdl_on_the_dummy_driver` test; the
   two run in parallel threads. Each has its own lock or none, and both passed in the run. Not a problem seen; noted.
7. `GamepadSlots::new` opens the attached pads when the `Platform` is created (FNA's `ProgramInit`); a pad that is attached
   later arrives as an event through `poll_events`.

**Vanilla differences:** none intended. The announced difference in plan 71 ("Gamepad dead zones and hot-plug") is not
new: the constants and the rule are the same; the source of the events is SDL3 (T2 to confirm the values).

**Handoff to 9b1/9b2 callers and 9f1**
- 10a or the client loop (`trs_client`): call `Platform::gamepads(main.block_entirely, focus.allow_input_processing_for_gamepad())`
  each tick, map to `GamepadState`, and fill `RawInput.gamepads`. The stick and trigger bits are already in `buttons_mask`.
- 9f1: run `FnaProbe` (T2) and the virtual-pad script against FNA on the same inputs; record the agreement in this section.

## 9d1 status (2026-12-17)

Code commit 357c72e (explicit paths; the commit first went in as ac7b8ec and was amended with the citation fixes, both
local and unpushed). This status: a second commit. Scope as the split table's row 9d1: `PlayerInput.cs` 1546-1693 (`DebugKeys`,
`FixDerpedRebinds`, `FixKeysConflict`, `ResetKeyBinding`, `CheckRebindingProcessGamepad`, `CheckRebindingProcessKeyboard`), the
glue from the controls screen's out events to profile writes, and `ControlsValues` read back each frame. Read for the
hand derivations: `UIManageControls.cs` 445-933 (`CreatePanel` setters and click handlers: sp1/sp2 750-822, sp3-sp8 457-503,
sp9-sp13 505-551, sp14-sp17 555-600, sp18 603-623, sp19 626-649, sp20 653-665, sp21/sp22 670-697, glyph 903-920, profile
switch 923-933, `GetCopyableProfileName` 723-731), `UIKeybindingListItem.cs` 28-40 (`OnClickMethod`), `PlayerInputProfile.cs`
287-330 (the copy functions), `PlayerInput.cs` 716-721 (`SetSelectedProfile`), 768-776 (`Save`), Redigit keyboard `Reset`
2077-2084, `Main.cs` 4308 (the only caller of `PlayerInput.Save`). No vanilla change, no snapshot, no input bit, no CALL op,
no command kind, no new dependency, no C# build (no C# touched). The FNA source was not read (not needed here).

**Files**
- `rust/crates/trs_input/src/rebinding.rs` (new): `RebindRefs` (`OriginalProfiles` and `_selectedProfile`, the values
  `ResetKeyBinding` reads), `fix_keys_conflict`, `reset_key_binding`, `fix_derped_rebinds`, the capture write, and
  `InputState::check_rebinding_process_keyboard` / `check_rebinding_process_gamepad` (the two capture branches; the
  `unimplemented!` stubs in `input_update.rs` are removed). 8 tests. `RebindRefs::none()` is a test-only helper.
- `rust/crates/trs_input/src/controls_glue.rs` (new): the mirror types of `trs_ui`'s out events and values (`ControlsOut`,
  `ControlsOption`, `SliderChange`, `SliderSetting`, `ResetGroup`, `DpadKind`, `Stick`, `DashPreference`, `ControlsValues`,
  `ControlsBindings`, `SliderValues`), `ControlsSettings` (the two values that are not `PlayerInput` state), `apply_controls_out`,
  `apply_controls_outs`, `flush_profile_changes`, `controls_values`. 13 tests, and a map reset test (14 in the file).
- `rust/crates/trs_input/src/input_update.rs` (edited): `run_input_tick`, `update_input`, `game_pad_input`, `keyboard_input` take
  `profile: &mut PlayerInputProfile` and `rb: RebindRefs`; the held `key_config` borrow is now `profile.mode(..)` at each use (the
  capture writes in the middle of a tick, and the callers return at once, as C# does); the rebinding calls pass the profile, the
  refs, the env and the new key name; the two stubs are removed (their bodies are in `rebinding.rs`). The existing tests use the
  new signature (`RebindRefs::none()`); their expectations are unchanged.
- `rust/crates/trs_input/src/player_input_profiles.rs` (edited): `InputProfiles::tick_parts()` returns the disjoint borrows of one
  tick (current profile mutable, the originals and the selected name, the triggers, `_buttonsLocked`).
- `rust/crates/trs_input/src/input_state.rs` (edited): `blocked_key: String` (`PlayerInput.BlockedKey`, PlayerInput.cs 245: vanilla
  declares it as "" and never assigns or reads it; kept as the same value), `profile_changed: bool` (a profile write is pending for
  `input profiles.json`), the module doc updated.
- `rust/crates/trs_input/src/replay.rs` (edited): `run_script_with` goes through `tick_parts` (no change to the dump format or to
  the three scripts' expected lines).
- `rust/crates/trs_input/src/lib.rs` (edited): `pub mod controls_glue;` and `pub mod rebinding;`.

**The mapping for the host (`trs_client`, step 9f2 or 10a; not written here)**
- `trs_ui::ControlsOut` to `trs_input::controls_glue::ControlsOut`: the six variants have the same names and fields. `Back`
  is the host's (`Main.menuMode`, the fancy UI close); `BeginRebind`, `SwitchProfile`, `ResetToDefaults`, `ToggleOption`,
  `Slider` go to `apply_controls_outs`.
- `ControlsOption`, `SliderSetting`, `SliderChange`, `ResetGroup`, `DpadKind`, `Stick` and `DashPreference`: one to one.
- `trs_ui::ButtonControlMode` (Hold, Click, OnAlways, OffAlways) to `trs_input::profile::ButtonControlMode` (`HOLD` 0, `CLICK` 1,
  `ON_ALWAYS` 2, `OFF_ALWAYS` 3). Both are the C# values.
- `trs_input::controls_glue::ControlsValues` is built by `controls_values(profiles, settings, state)` each frame and copied field
  by field into `trs_ui::ControlsValues`; `bindings.by_mode` is indexed by `InputMode as usize` (Keyboard 0, KeyboardUI 1, Mouse 2,
  XBoxGamepad 3, XBoxGamepadUI 4), the same order as `trs_ui`'s `Index` (`controls_screen.rs` 51-53).
- `trs_ui::ControlsScreen::take_draw_events` (the slider drags) and `update` (the clicks) are the source of the events.

**Behaviour (what the code does, in vanilla's order)**
- Listen: `BeginRebind { bind_name, mode }` calls `listen_for` unless the same bind is already listened for; a non-editable bind
  (`bind_name` None) calls `listen_for(None, mode)` (UIKeybindingListItem.cs 28-40).
- Capture (keyboard listen in Keyboard or KeyboardUI, gamepad listen in XBoxGamepad or XBoxGamepadUI): the lock becomes 3,
  the navigator point is remembered, sound 12 plays, the key is written (a key already in the bind is removed from it, any other
  key replaces the list), `listen_for(None)`. The keyboard capture also sets `env.block_key` to the key (`Main.blockKey`).
  Then `FixDerpedRebinds` runs and `OnBindingChange` is queued. The return is the lock (3, so `KeyboardInput` and
  `GamePadInput` return without processing that tick, as C#).
- A keyboard key during a gamepad listen (or a pad button during a keyboard listen) matches no branch: `FixDerpedRebinds`,
  `OnBindingChange`, and the return is the lock (0 here, so the key is processed as usual). This is the C# behaviour, kept.
- `FixKeysConflict`: each pair of the three binds (MouseLeft, MouseRight, Inventory) loses the keys they share, once per pair,
  in the first list's order. `FixDerpedRebinds`: each mode but Mouse; a bind with no key is reset to the source profile
  (the selected profile when it is an original, else "Redigit's Pick").
- `ResetToDefaults`: the source is the original named by the screen (the current profile when it is an original, else
  "Redigit's Pick"), then the copy function of the group, with the input mode (the gamepad copies ignore the mode, as vanilla).
- `SwitchProfile`: `SetSelectedProfile`.
- `ToggleOption(DpadLayout)`: enable clears the other layout's four binds in both gamepad modes and sets the own four to Up,
  Right, Down, Left; disable clears the own four in both modes. The screen decides `enable` (the layout is on: disable).
- `ToggleOption(ThumbstickInvert, PanControl)` write the profile fields; `DashControl` and `GlyphStyle` write `ControlsSettings`
  (not the profile, not saved by this file).
- `Slider`: `sp3` to `sp8` set the dead zone field of the bind (sp3 TriggersDeadzone, sp4 InterfaceDeadzoneX, sp5 LeftX, sp6
  LeftY, sp7 RightX, sp8 RightY); `sp18` sets `HotbarRadialHoldTimeRequired`; `sp19` sets `InventoryMoveCD`. The screen computes
  the value (`trs_ui` `slide`); a bind and a setting that do not match are not written.
- Save: every profile write sets `profile_changed`; `apply_controls_outs` and `flush_profile_changes` write `input profiles.json`
  through `InputProfiles::save` (the same text as `PlayerInput.Save`) and clear the flag only when the write succeeds.

**Tests and checks run**
- `cargo build --release --workspace` (from `rust/`): exit 0; no warning from `trs_input` (the warnings shown are in
  `terraria_rs`, `trs_client`, `trs_ui`, `trs_present`, not touched).
- `timeout 100 cargo test --release --lib -p trs_input`: 430 passed, 0 failed, 1 ignored (`write_rust_dumps`). The 22 new tests
  are in `rebinding` (8) and `controls_glue` (14, the 13 named below and the map reset). Note that the count at 9a5 (193) was
  not the count at HEAD before this sub-step, so the 430 is the whole crate, not a delta from a measured baseline.
- The new tests, with the C# they rest on:
  - rebinding: `fix_keys_conflict` (shared key removed from both, once); a keyboard capture writes the key, sets the lock to 3,
    ends the listen, sets `blockKey`, queues sound 12 and `OnBindingChange` (1610-1616, 1655-1691); a key already bound is
    removed (Jump is Space, 2083; the second press empties it); Escape is captured like any key; the conflict after a capture
    (MouseRight Escape, Inventory Escape) empties both and resets them: MouseRight Mouse2 (2078), Inventory Escape (2084); a
    gamepad capture writes the button and a second press removes it; a keyboard press during a gamepad listen runs only the fix
    and the binding change; a key read on tick 1 is captured on tick 2 (the keyboard lag, Main.cs 18583-18584).
  - controls_glue: the initial values (the Custom profile on the Redigit preset; TriggersDeadzone 0.3f at 37, HotbarRadialHoldTime
    16 at 35, InventoryMoveCD 6 at 57; the Redigit keyboard binds 2077-2084); the listen rules (UIKeybindingListItem.cs 28-40);
    the conflict through the glue; a second press through the glue; `ResetToDefaults` Gameplay copies Jump back to Space (2083)
    and Hotbar leaves Jump alone (`CopyHotbarSettingsFrom` copies only the hotbar keys, PlayerInputProfile.cs 298-306); the
    profile switch, and the saved file names the new profile (`"Selected Profile"`, written first, PlayerInput.cs 768-776);
    the saved file after a deadzone change equals the file before with the Custom profile's `"Gamepad - TriggersDeadzone"` (the
    last profile in the file) changed from 0.3 to 0.5 (a float prints as its shortest form); the D-pad layouts (SnapButtonClick
    768-783 and RadialButtonClick 804-819 for the set and clear; the first branches 758-766 and 792-802); the stick inverts; the
    pan modes (sp21 is keyboard, sp22 gamepad); the dash and glyph values reach the settings and no profile flag; each slider
    field; `Back` writes nothing; a gamepad capture (`BindingChange` and sound 12 queued).
  - `ControlsValues` after each step: checked in the tests above (`controls_values` after each out event that the test names).
- Tests were not run on the C# side: no probe, no oracle, no hash, no game.

**Not run**
- The scripted T1 comparison of a rebinding session against vanilla (listen, press, conflict, reset, profile switch, a deadzone
  slider; the same profile dump and the same saved copy as vanilla): owed at the 9f1 checkpoint, as the row says. No probe rows
  for the rebinding session exist yet; they need the controls screen's events in the `input_script.tsv` format (9f1).
- `InputProfileProbe` (T4) and the vanilla save of the copy: not run (9a3b's own gap).
- No C# build: `csharp/` is not touched.

**Gaps and open questions**
1. **Escape (please confirm).** Vanilla has no cancel for a listen: the capture reads the key as any other key, and nothing in
   `UIManageControls` or `UIKeybindingListItem` handles Escape while listening (the only `ListenFor` callers are
   `UIKeybindingListItem.OnClickMethod`). So Escape binds the listened key, as the code does. The brief said "Escape ... as
   vanilla", which I read as this. If you expected a cancel, that would be a vanilla difference to decide.
2. **When `input profiles.json` is written.** Vanilla writes it in `PlayerInput.Save`, called from `Main.SaveSettings` (Main.cs
   4308). The port writes after each controls-screen change or capture (plan 71 row 9d1: "a save of input profiles.json"). The
   text is the same; the timing differs (a crash between the two loses the change in vanilla, not here). Approve or ask for the
   vanilla timing (then `flush_profile_changes` moves to the settings save at 9f2).
3. `Main.blockInput` (set to false by the capture, PlayerInput.cs 1665, 1683) is not modelled: vanilla declares it false (Main.cs
   1826) and sets it only to false, so the write changes nothing; the readers are the item-use gates in `Player.cs` and
   `Main.cs` 17532.
4. `DashControl` and `GlyphStyle` are caller values (`ControlsSettings`): the caller must save them with its config (vanilla's
   `Player.Settings.DashControl` and `GlyphTagHandler.GlyphStyle`, saved in `config.json`, Main.cs 4296-4308 region).
5. The `AllowEditing` gate of the D-pad layouts and the invert toggles is `trs_ui`'s (its `item_click`), not repeated in the glue:
   the events exist only when editing is allowed. The pan and dash toggles have no gate in vanilla either.
6. The gamepad slider path (`UILinksInitializer.HandleSliderHorizontalInput`, the `IsMouseHovering && AllowEditing` gamepad
   action in `UIManageControls.cs` 463-503) is not ported here: it belongs to the gamepad page of the controls screen (9c8a),
   as `trs_ui` says (decision 127).
7. A capture on a listened bind that is missing from `KeyStatus` panics (C# throws `KeyNotFoundException` on the same read).
   No such bind exists in the presets.
8. `ResetToDefaults` with an `input_mode` the copy does not use (the gamepad copies) changes the same keys in both gamepad modes,
   as vanilla does; the mode argument is ignored there.

**Vanilla differences:** none in the file's contents. The save timing (gap 2) and the `Escape` reading (gap 1) are the two points
to check; neither changes the gameplay or the visuals.

**Caller inputs and outputs**
- In: `InputProfiles` (after `initialize`), `ControlsSettings`, `InputState`, the `ControlsOut` batch of the frame.
- Out: `apply_controls_outs` returns whether the save succeeded; `controls_values` returns the `ControlsValues` of the frame;
  `run_input_tick` (through `tick_parts`) writes the profile on a capture and queues `InputEffect`s in `env.effects` (the
  `BindingChange` and `PlaySound(12)` of a capture are there; the host plays the sound and calls the screen's refresh).

**Client-kept structs:** `InputProfiles` (9a3b), `InputState` and `InputEnv` (9a4a, 9a4b), `ControlsSettings` (new; the caller
owns it with the config). None is in the snapshot.

**Handoff to 9e1 and 9f1**
- Per tick (10a or the 9f1 harness): `let (p, rb, t, l) = profiles.tick_parts(); state.run_input_tick(p, rb, t, l, &raw, &mut env);`
  then apply `env.effects` in order, then `flush_profile_changes(&mut profiles, &mut state)` once the frame's events are applied.
- Per frame while the controls screen is open: `controls_values(&profiles, &settings, &state)` into the screen (after the mapping
  above), then the screen's events through `apply_controls_outs`.
- 9f1: the T1 rebinding script needs the controls screen's events written as input rows (the same format as the other scripts)
  and the vanilla side of the same session; the expected rebinding lines are the ones in the tests above (the conflict and the
  reset are the most informative, because they change the most binds in one tick).
- 9f2 close-out: call `PlayerInput.Save`'s equivalent (`InputProfiles::save`) from the settings save (gap 2, if vanilla timing is
  wanted) and load `ControlsSettings` from the config (gap 4).

## Coordinator notes after 9d1 (2026-12-17)
- Escape during a rebind listen is bound as a normal key (vanilla has no cancel): matches vanilla, no decision.
- Save timing of `input profiles.json`: the port writes after each controls change; vanilla only in `Main.SaveSettings` (Main.cs 4308). Same text, different timing. DEFAULT = vanilla timing: 9f2 moves the save to the settings-save point (no decision needed; the user may override at the 9f1 checkpoint).

## 9e1 status (2026-12-17)

Code commit f41dce8 (explicit paths). This status: a second commit. Scope as the split table's row 9e1 (not split): kinds 2-10
live drivers and the click router. No vanilla change, no snapshot, no new input bit, no CALL op, no command kind, no wire
change (kinds 2-10 are the `player.rs` 1807-1884 formats, reused as they are). No new external dependency. One workspace-internal
edge: `trs_client` -> `trs_input` (for `RawInput`/`Keys`; `trs_input` has no dependencies, so no cycle). The FNA source was not read.

**Files**
- `rust/crates/trs_client/src/senders.rs` (new): `CommandQueue` (push, `len`, `is_empty`, `fill(&mut PlayerLocalInput)`: copies
  waiting records into the free slots after `command_count`, at most 4 in total, FIFO, the rest stays queued); `shop_facts_word`,
  `shop_buy_record`, `shop_buy_from_out` (kind 10); `inv_sort_record` (kind 9); `chest_button_from_out` (kind 8, buttons 0-4 only).
- `rust/crates/trs_client/src/click_router.rs` (new): `ClickClocks` (`end_draw`, `pause`, `left_press`, `right_press`,
  `consume_left`), `mouse_buttons(&RawInput)`, `shift_held`, `control_held`, `SlotFacts`, `RouteInput`, `ClickRouter`
  (`route_slot`: kinds 2, 3, 4, 5, 6; `route_inventory_sort`: kind 9).
- `rust/crates/trs_client/src/lib.rs`: `pub mod click_router; pub mod senders;`. `Cargo.toml` and `rust/Cargo.lock`: the `trs_input` edge.
- `item_inputs.rs`: not changed. Its record builders (`slot_left_record`, `slot_right_record`, `slot_alt_record`,
  `slot_toggle_record`, `slot_equip_record`, `chest_button_record`) are reused as they are.

**Tests (all run, all pass)**
- `cargo build --release --workspace`: finished, no errors.
- `timeout 100 cargo test --release --lib -p trs_client`: 128 passed, 0 failed (the 17 new ones: 6 in `senders`, 11 in `click_router`).
- `senders`: the queue copies at most 4 and carries 2 records to the next tick with the new one behind them (push order kept, none
  dropped); the queue fills only the free slots after `command_count`; the shop word (cursor override 2 sets bit 16; the 0x1_0005
  fixture of `u56_slot.rs` kind 10 test); a shop candidate gives the same ints as that fixture; the sort record carries only the
  pending bit; the chest out maps buttons 0-4 and no others (5 and 6 are the client's rename).
- `click_router`: the clocks give an edge only after a free draw (not at start, not while held, not after a pause); a plain left
  press equals `slot_left_record` with the boolean flags; kind A (favourite) needs the edge, `cursorOverride == 3` and
  `canFavoriteAt`; kind D (trash, action 6) with the menu flag; the chat click (cursor 2) pushes no left record; kind C carries the
  stack-split clocks (equal to `slot_right_record`); kind E for the equipment branch; contexts other than 0 and 2 push nothing;
  the sort button: outside the box nothing, inside on an edge kind 9 and the release consumed, held next tick nothing, pending
  keeps the release and sets the flag, the gate and `IgnoreMouseInterface` close it.

**Client-kept structs (UI only, none in the snapshot)**
- `ClickClocks` (new, 9e1): `Main.mouseLeftRelease` (Main.cs 1764) and `Main.mouseRightRelease` (Main.cs 1766). Set by
  `end_draw` = `!mouseLeft`, `!mouseRight` at the end of the draw (Main.cs 63830-63838; the same values at 63508 and 63546).
  Cleared by the pause (17323-17324), by the sort click (42778-42780) and by the consumed clicks listed in the gaps. Start `false`
  (static bool).
- `StackSplitClocks` (8d2a, reused): `stackSplit`, `stackDelay` (Main.cs 1778), `stackCounter`, `timesTriedToFastStack` (63172),
  `superFastStack`, `quickCraftStackSplit` (update 63840-63848). The shop and kind C records read it; no change here.
- `cursorOverride`: a caller value (the hover code's `ItemSlot.OverrideHover` sets it; `trs_ui/src/cursor.rs` 87 holds it for the
  cursor). The router takes it as an input; nothing in `trs_client` produces it yet.
- `mouseLeft` / `mouseRight`: the caller passes `Triggers.Current.MouseLeft` / `MouseRight` (PlayerInput.cs 905 gives
  `Main.mouseLeft`). `mouse_buttons(&RawInput)` reads the raw XNA buttons 0 and 1 instead; use it only in a harness with no binds.

**Caller inputs and outputs**
- In (per tick, from the UI and the snapshot): the hovered slot (`context`, `slot`) and its `SlotFacts` (stack, `CanBeEquipped`,
  dye, `OpenableBag`, `HasItemSwap`, `canFavoriteAt`, `canItemSwapAt`) from `item_inputs::SlotInput`; the mouse buttons; `cursorOverride`;
  shift and control (`RawInput.keys` through `shift_held`/`control_held`); `UsingGamepadUI`; `LocalPlayerHasPendingInventoryActions`;
  `mouseItem` cannot stack and fits-ammo; `itemAnimation`, `itemTime`; `ShiftInUse` with a valid tile entity; the menu-open and
  Journey flags; the mouse position and `IgnoreMouseInterface` for the sort button; the `ChestPanelOut`, `ShopPanelOut`,
  `InventorySortOut` of the frame.
- Out: records pushed into a `CommandQueue`, then `fill(&mut PlayerLocalInput)` once per tick (at most 4); `route_slot` returns the
  count pushed; `route_inventory_sort` returns true when it pushed kind 9.

**Vanilla lines these follow:** `ItemSlot.Handle` 560-570 (LeftClick and RightClick every frame, MouseHover after); `LeftClick`
886-925 (pending return, `newAndShiny = false`, `flag = mouseLeftRelease && mouseLeft`, `OverrideLeftClick` only on that flag,
`PickItemMovementAction` and the `num != 3 && !flag` return); `OverrideLeftClick` 702-740 (cursor 2 chat, 3 favourite or loadout
share, 6 trash); `RightClick` 1614-1680 (pending, `itemAnimation`, shop context 15, `!mouseRight` return after the clear, openable
bag, item swap, equip branch, `stackSplit > 1` return); sort button Main.cs 42771-42796 (hover box 534..=564, 244..=274, click
`mouseLeft && mouseLeftRelease`, `mouseLeftRelease = false`, sound 12).

**What was NOT run:** no live driver against the sim or the oracle, no probes, no batteries, no game, no hash checks (compile-only,
per the brief). No C# build (no C# or rewriter change).

**Gaps and differences (to decide or to close in 9f1)**
1. **Kind 7 (`HIDE_TOGGLE`) is not routed.** `trs_ui` has no hide-icon out event (none found by grep); the builder `slot_hide_record`
   exists. Needs the out event first.
2. **The cursor-6 choice is the caller's.** The router sends kind D when `cursorOverride == 6`; the producer (vanilla's
   `OverrideHover` and `GetAlternateClickAction`) is not ported in `trs_client`.
3. **Chat click (cursor 2) pushes nothing.** `ChatManager.AddChatText` is a client effect owned by step 8e2m; the click is consumed
   in vanilla and not in the router (no release change).
4. **Only contexts 0 and 2 are routed.** Equipment contexts 3, 4, 32, the shop's left click (context 15) and the chest's slot clicks
   push nothing. Kind C for context 15 is the shop out's kind 10 instead.
5. **In-frame consumption by the sim is not modelled.** Vanilla's branches clear `mouseRightRelease` and `mouseLeftRelease` in the
   same frame (ItemSlot.cs 1780, 1986, 4226; Main.cs 42135, 42161) so later UI in the frame sees no press. The sim cannot write the
   client clocks. 9f1 must decide how the executor's DONE result returns the consumed flags (or the router must read the outcome).
6. **Records every hovered tick (design choice).** Vanilla calls `LeftClick` and `RightClick` every frame for the hovered slot
   (`Handle`), and `RightClick` clears `newAndShiny` before its button test, so the router sends kinds B and C each tick while a
   slot is hovered; the sim's branches test the flags. Cost: two records per hovered tick. With a chest button, a shop buy or the
   sort in the same tick the count can exceed 4, which the carry-over absorbs (tested) but a sustained backlog would lag. Reconsider
   if the 9f1 check shows an effect on a press-free tick.
7. **Sort click with pending actions.** Vanilla's hover needs `!pending`, so no click runs then. The router still sends kind 9 with
   the pending flag on a press in the box (the wire says the flag is the pending bit), and does not consume the release. The sim must
   decline on the flag. Decision needed only if the sim does not.
8. **Double-click: none.** Vanilla's `ItemSlot.cs` has no double-click handler (grep: no match); a click is a press edge
   (`mouseLeft && mouseLeftRelease`). The router has no double-click window either. Shift-click is the flag `SLOT_L_FLAG_SHIFT_HELD`
   (decision 36), not a timing.
9. **The 8d battery fixtures were not found.** A grep for `battery` in `trs_client` and `trs_ui` finds no fixture file. The tests
   check each kind against the `item_inputs` builders with the same facts and literal ints, which is the closest available.
10. **`mouse_buttons` takes raw buttons, vanilla takes `Triggers.Current`.** See the client-kept list.

**Vanilla differences:** none intended. Gameplay is the sim's; the client sends the same facts vanilla's branches test. Gap 5 is
the point most likely to differ (a second press in one frame); gap 6 is a cost, not an effect.

**Open questions:** (a) gap 5: how the consumed release flags return from the sim (a DONE field or a router-side rule);
(b) gap 6: keep the every-hovered-tick records, or send only with a button held (the `newAndShiny` clear would then need another path);
(c) gap 1: whether kind 7 is wanted before the hide-icon out event exists.

**Handoff to 9e2 and 9f1**
- Per tick, in this order: the UI runs and writes its out events (`ChestPanelOut`, `InventorySortOut`, `ShopPanelOut`); then
  `ClickRouter::route_inventory_sort` (before the slot routing, as Main.cs 42778 is in the inventory draw); then
  `route_slot` for the hovered slot; then `chest_button_from_out`, `shop_buy_from_out` into the queue; then `queue.fill(&mut input)`.
  At the end of the draw: `router.clocks.end_draw(mouse_left, mouse_right)`. On a pause: `router.clocks.pause()`.
- 9e2 (kinds 11-12) reuses `CommandQueue` and `ClickClocks`; the craft click and the reforge click are new out events (`CraftingPanelOut`
  has none today).
- 9f1 must settle gap 5 before the `TRS_INPUT=1` harness is trusted for clicks, and wire `Triggers.Current` into `mouseLeft`/`mouseRight`.

## 9e3 status (2026-12-17)

Code commit 14c3d5e (explicit paths). This status: a second commit. Scope as the split table's row 9e3 (not split): kinds 13-22
as pure builders. No vanilla change, no snapshot change, no new input bit, no CALL op, no command kind, no wire change (the
`*_cmd` word formats and the `ints` layouts of `player.rs` 1807-1884 are used as they are). No new dependency and no new crate
edge (`trs_client` already depends on `trs_ui` and `terraria_rs`). No FNA source was read for this stop. `senders.rs` is 657
lines (below the 1,500 limit), so no `senders_ui.rs`.

**Files**
- `rust/crates/trs_client/src/senders.rs`: the builders for kinds 13-22 (after the 9e1 builders, before the 9e1 tests); the
  9e1 `CommandQueue` is used as it is (4 records per tick, carry-over). New test module `tests_9e3` (10 tests).
- `rust/crates/trs_ui/src/creative_sacrifice.rs`: `SacrificeView` and `SacrificeRequest` gain `slot_stack: i32` (the slot's stack;
  no snapshot field). `request()` copies it. Existing test literals gain `slot_stack`; one test asserts the stack passes through.
- `rust/crates/trs_ui/src/ui_commands.rs` (test-table only, no runtime change): kinds 9, 10 and 13-22 are marked `RecordBuilt`
  (the `SenderStatus` table), and the test counts become kinds 9, 10 and 13-22 built, kinds 11 and 12 not built. This test was
  failing since 9e1 (its `INV_SORT` and `SHOP_BUY` builders were not in the table); it passes now.

**Builders (UI out event in, record out)**
- Kind 13 `RESPAWN_SKIP`: `respawn_skip_from_out(&YouDiedOut, allowed)`. Record only when `skip_respawn_requested` (the edge). The
  edge bit is set by the event; `allowed` is the sender fact `AllowsRespawnTimerSkip()`. `ints = [SkipWord, 0, 0]`.
- Kind 14 `NPC_TALK`: `npc_talk_from_click(NpcClick::Talk(slot), TalkWord)`. `ints = [slot, TalkWord, 0]`.
- Kind 15 `ELDER_SLIME_FREE`: `elder_slime_free_from_click(NpcClick::ElderSlimeFree(slot), FreeWord)`. `ints = [slot, FreeWord, 0]`.
- Kind 16 `HAIR_CHANGE` and kind 17 `HAIR_BUY`: `HairSender` (client-kept style and colour, 0xRRGGBB) with `on_event(&HairEvent,
  HairWord)`. `SetHair` and `RestoreHair` give a kind 16 record; `SetHairColor` gives one only when the colour changed; `Purchase(price)`
  gives kind 17 with `pack_buy_colour(colour, word with buy bit)` and the price. Kind 16 masks the buy bit to 0. Other events: nothing.
  `rgb_int` drops the alpha.
- Kind 18 `DRESSER_APPEARANCE`: `dresser_from_out(&DresserOut, voice_variant, DresserWord)`. The selector comes from the frame's
  events: `NetAppearanceSync` gives Save (1, voice 0); `PlayVoiceSample` gives Sample (3, the voice variant when 0..=3, else 0);
  `CloseWindow` with `SetColors` gives Cancel (2, voice 0). The word is the caller's as given.
- Kind 19 `PYLON_TELEPORT`: `pylon_from_out(&PylonOut)`: `PylonOut.click` gives `ints = [index, PylonClick::facts_word(), 0]`.
- Kind 20 `EMOTE_PICK`: `emote_pick_from_out(&EmoteMenuOut, window_open, &EmoteUnlocks)` (and `emote_pick_record`). The 27 unlock
  bits are `emote_unlock_bits` (the `EmoteUnlocks` field order, which equals `emote_cmd::UNLOCK_NAMES`); the click bit is set by the
  pick. `ints = [id, EmoteWord, 0]`.
- Kind 21 `SET_POWER`: `set_power_from_out(&CreativeMenuOut, PowerWord)` (the click bit is set: the event is a click or a slider
  commit) and `set_power_record`. `power_value_bits`: a flag as 0/1, an int as itself, a float as its `f32` bits (-0.0 sent as +0.0).
  The slider producer `SliderDrag::new(power_id, current)` with `update(fraction, PowerWord)`: one record per change of the fraction
  (the same fraction, NaN and values outside 0..=1 give nothing; the click bit is set). Tested: six changes in one tick give four
  records in the queue and two carried to the next tick.
- Kind 22 `SACRIFICE`: `sacrifice_from_out(&SacrificeOut, SacrificeWord)`. The count is `min(clamp(needed - have, 0, needed), slot
  stack)` (the sacrifice's own rule); `count_fits` is set by the count. No record for a count of 0 (vanilla's `CannotSacrifice`), for
  an empty needed count, or for a non-request event. `ints = [item, count, SacrificeWord]`.

**Tests (all run, all pass)**
- `cargo build --release --workspace`: finished, no errors.
- `timeout 100 cargo test --release --lib -p trs_client`: 138 passed, 0 failed (the 10 new ones: kind 13; 14 and 15; 16; 17; 18;
  19; 20; 21 (the power words); 21 (the slider drag and the queue); 22).
- `timeout 100 cargo test --release --lib -p trs_ui`: 1172 passed, 0 failed (includes the 13 sacrifice tests and the sender
  status table).
- No C# or rewriter change, so no C# build was run.
- Each test packs the record and decodes the word back with the matching `*Word::decode`, and checks the `ints` against the layout
  in the `*_cmd.rs` module comment (not against a battery: the 8d battery fixtures were not found in 9e1 either).

**Client-kept structs (UI only, none in the snapshot)**
- `HairSender` (new, 9e3): the player's hair style and colour as the sender last saw them (0xRRGGBB); updated by its events.
  Initialised by the caller from the player's hair style and colour.
- `SliderDrag` (new, 9e3): the last fraction sent for one power's slider (`f32` bits). Initialised from the slider's value when
  the drag starts.
- `CommandQueue` (9e1): used as it is for all records of the tick.

**Caller inputs and outputs**
- In: the UI out events (`YouDiedOut`, `NpcClick`, `HairEvent`, `DresserOut`, `PylonOut`, `EmoteMenuOut`, `CreativeMenuOut`,
  `SacrificeOut`); the sender facts each builder takes (`SkipWord.allowed`, `TalkWord`, `FreeWord`, `HairWord`, the dresser's voice
  variant and `DresserWord`, the emote's window and `EmoteUnlocks`, `PowerWord`, `SacrificeWord`); the sacrifice view's `slot_stack`.
- Out: `PlayerLocalCommand` records (kinds 13-22), to be pushed into a `CommandQueue` and filled into `PlayerLocalInput` once per tick.

**Vanilla lines these follow:** `YouDiedOut` jump edge (`Main.DrawInterface_35_YouDied` 46283-46313, the skip word of
`respawn_skip_cmd.rs`); `HoverOverNPCs` (Main.cs 43893-44023 talk, 43913-43935 elder slime) for kinds 14/15; the hair window
(`Main.DrawHairWindow`, 44569-44898, `hair_cmd.rs` head comment) for kinds 16/17; the clothes window (`OpenClothesWindow` 45064,
`CancelClothesWindow` 45093, `SaveClothesWindow` 45118, the click rule 45317-45322) for kind 18; `TeleportPylonsMapLayer.Draw`
30-111 (`pylon_cmd.rs`) for kind 19; `EmoteButton.LeftClick` 95-100 for kind 20; `CreativePowersHelper` and the powers' setters for
kind 21; `UICreativeInfiniteItemsDisplay` 464-486 and `CreativeUI` 266-329 for kind 22.

**What was NOT run:** no live driver (no UI scene feeds these builders in a running client yet), no probes, no batteries, no game,
no hash checks (compile-only, per the brief). No C# build.

**Gaps and differences (to close in 9f1 or with the caller)**
1. **Dresser commit has no event of its own.** Save and Cancel are read from the markers (`NetAppearanceSync`, and `CloseWindow`
   with `SetColors`). The click bits of the word (`click_save`, `click_cancel`, `quiet`) are the caller's; the builder does not
   check that they agree with the selector. If the caller's bits disagree, the sim's verdict decides (it declines).
2. **Kind 18 sends one record per frame.** The first decisive event of the frame gives it; a frame with two dresser actions sends
   one. Whether vanilla can run two of these actions in one frame was not checked here; a second action in the frame is not sent.
3. **Hair colour dedupe is a design choice.** A record per colour change, not per frame (vanilla writes `selColor` every frame, the
   sim only needs the final colour). The style click always sends.
4. **Kind 21 slider drag: no UI slider feeds `SliderDrag` yet.** The creative menu's slider produces only `SetPower` on commit;
   the per-frame fraction comes from the caller in 9f1 (the producer is the drag's own frame value).
5. **Kind 22 needs the slot stack from the caller.** `creative_sacrifice.rs` has no caller in `trs_client` yet; the view's
   `slot_stack` is 0 in every existing test literal except the one that asserts it.
6. **Kinds 16-22 decline in multiplayer in the sim** (decisions 113, 129); the sender still sends, as the brief says.
7. **Kind 13 `allowed` is a caller fact.** `AllowsRespawnTimerSkip` reads blockers that are managed-side (the v55 section fold). The
   event is raised only on the jump edge, so the record exists only on the edge.
8. **Kind 14 is one click per tick (`NpcClick` is one `Option`).** The caller passes the one click it found; whether vanilla can click two NPCs in one frame was not checked here.

**Vanilla differences:** none intended. The senders give the sim the same facts vanilla's branches test; gaps 1 and 4 are the points
to check in the live run (the click bits and the per-frame slider value).

**Open questions:** (a) gap 1: is the Save/Cancel marker rule enough, or should `DresserOut` carry an explicit commit event (a
`trs_ui` change, not made here); (b) gap 4: the drag frame's fraction for the creative slider, to be read from the slider port in
9f1.

**Handoff to 9e2 and 9f1**
- 9e2 (kinds 11-12) builds on `CommandQueue` and `ClickClocks` as 9e1 did. Kinds 11 and 12 are still `NotBuilt` in the sender table.
- 9f1 wires these builders into the per-tick collector: push the out events' records into the `CommandQueue` in the order of the
  UI draw, then `queue.fill(&mut input)` once per tick. The kind 21 slider `SliderDrag` is created at the drag start.

## 9e2 status (2026-12-17)

Code commit 35747ab (explicit paths). This status: a second commit. Scope as the split row: part A, kind 11 CRAFT (the craft click
as an out event, the sender, and the approved quick-craft bit), part B, kind 12 REFORGE (the reforge panel, its out event and the
sender). No snapshot change, no new command kind, no new CALL op, no input bit, no dependency. `pristine/` not edited. FNA not read.

**Files**
- `rust/crates/terraria_rs/src/player/craft_cmd.rs`: `CraftWord.quick_craft` (bit 27), `CRAFT_WORD_RESERVED` now bits 28..31,
  `CraftVerdict::QuickCraft` (checked right after `Pending`). Tests: the word round trip with bit 27, bit 28 reserved, a quick craft
  declines.
- `rust/crates/trs_ui/src/crafting.rs`: `CraftingPanelOut.craft: Option<CraftClick>`, `CraftClick { recipe, button }`,
  `CraftGate` (the Main values the click reads: focus, guide air, using or reusing, locked, prevent, current recipe and its
  max-one flag, `stackSplit`, hover override, `allowed_to_craft`), `craft_click(recipe, held, left, &gate)` (Main.cs 43147-43193).
  The panel sets `craft` only when the mouse is on the result slot (`hovered_result`); the click is HELD (`mouseLeft ||
  mouseRight`), not the release, as in vanilla. `CraftingPanelInput.craft` is new (a field of the input struct). Tests: 4 in
  `craft_click_tests`.
- `rust/crates/trs_ui/src/reforge_panel.rs` (new, registered in `lib.rs`): `reforge_price` (Main.cs 42484-42491), `reforge_coins`
  (42493-42521; display at least 1 copper, the buy uses the unclamped price), `ReforgeState` (`scale`, `mouse_reforge`,
  `cooldown`; `step_scale` = 42446-42462), `ReforgeInput`, `ReforgeOut` (`close_menu`, `has_item`, `price`, `savings`, `hovered`,
  `hover_text`, `hover_sound`, `click`, `button_frame`, `button_centre`), `reforge_panel` (draws the 30 by 30 `Images/UI/Reforge_0`
  or `_1` at (120, 310), scale `reforgeScale`, origin at its middle). Click gate: `mouseLeftRelease && mouseLeft && cooldown <= 0 &&
  buy_affordable` (`BuyItem` is the caller's fact). Tests: 4.
- `rust/crates/trs_client/src/senders.rs`: kind 11 `craft_record(recipe, button, CraftWord)`, `craft_from_out`,
  `craft_quick_record` (the gamepad route: bit 27 set, button 0); kind 12 `reforge_record(price, ReforgeWord)` (`price_words`),
  `reforge_from_out` (only `click`, word menu open and cooldown ready). Tests in `tests_9e2`: 6 (craft record for recipes 0-19 and
  both buttons, hand-derived; the 8d6 fixtures are the recipe-list tests of 8d6a, not record fixtures, so no fixture was reused).
- `rust/crates/trs_ui/src/ui_commands.rs`: kinds 11 (CRAFT) and 12 (REFORGE) marked `RecordBuilt` with their UI events
  (`CraftingPanelOut`, `ReforgeOut`); the registry test now expects no unbuilt kind in 9..=22.

**Rust layout diff (for VALIDATION_RULES: a user-approved layout change, no new kind):** kind 11 facts word `ints[2]`:
bit 27 = `quickCraft` (new, approved 2026-12-17); bits 28..31 reserved (were 27..31). Nothing else in kind 11 or kind 12 changed.
Kind 12 is unchanged (the layout of decisions 85-91 as `reforge_cmd.rs` already has it).

**C# diff: NONE.** No file under `csharp/`, `server/`, `host/` or `tools/` changed, so no build script was run. Reasons:
1. The native craft declines a quick craft (`QuickCraft` verdict). Vanilla's quick path places the result with `LocalPlayer.GetItem`
   (Main.cs 43514-43523, which runs for every quick craft with a non-air result), and that is not ported natively. So the bit is
   read by the verdict only, and a quick record never reaches CALL op 13. The managed side runs the vanilla quick code: the gamepad
   route `UILinksInitializer.cs` 2228 already calls `CraftItem(recipe, 1, quickCraft: true)` in managed code.
2. No C# executor reads kind 11's facts word (grep of `csharp/` and `server/` for `CraftWord`, `ints[2]` and the kind 11 readers:
   none). The `CraftingRequests` mirror (`server/Terraria/GameContent/CraftingRequests.cs`) has `quickCraft` only as the
   parameter of `CraftItem`; it needs no change because nothing passes it from the record.
3. Op 13 (`PlayerSlotCalls.cs` `CraftGranted`) keeps its glow flag. A future native quick craft would clear `CraftGlow` (vanilla's
   `OnCraft` sets the glow only when not quick, CraftingEffects.cs 16-25) when the GetItem placement is ported; not done here.
   Not verified by a probe.

**Vanilla differences:** none intended. The quick craft is managed (as before). The reforge panel's text and coin pictures are
not drawn yet (below), so the reforge panel is not vanilla-identical on screen until they are.

**Tests:** `cargo build --release --workspace` (from `rust/`): finished, 0 errors. `timeout 100 cargo test --release --lib -p trs_client`:
143 passed, 0 failed. `-p trs_ui`: 1180 passed, 0 failed (the registry test `sender_status_equals_what_trs_client_contains` was the
one edit it needed). `-p terraria_rs -- craft`: 31 passed, 0 failed. Counts of the new tests: craft_cmd 1 (edited), crafting 4,
reforge_panel 4, senders 6.

**Not run:** no live driver, no probe, no oracle, no draw compare, no play test (as the brief says). No C# build (no C# changed).

**Gaps and open questions**
1. **Reforge draw is partial.** Not drawn: the savings line's coin pictures (`ItemSlot.DrawSavings`), the colour-coded price text
   (`[c/hex:n word]` tags, `ChatManager.DrawColorCodedStringWithShadow`), the reforge item slot (slot 5 at (50, 270): `ItemSlot.Handle`
   and `Draw`), the no-item text (`Lang.inter[20]`) and the hover name. These are data in `ReforgeOut` (`savings`, `has_item`,
   `hover_text`) for the caller; the 8d1 slot draw and the chat-tag draw are the callers' to add. Named gap, not a vanilla
   difference in logic.
2. **Reforge: no screen or layer registration.** `reforge_panel` is not in the screen or layer registries (no clear place found in
   `screen_registry`/`layers` for the inventory's reforge block; the caller of `DrawInventory` owns it). Open.
3. **Reforge: `UILinkPointNavigator.SetPosition(304, ...)`** is not called (the 9c-page owner does it from `button_centre` plus
   `size / 4`).
4. **Craft click: which recipe.** The click is taken for the shown recipe while the mouse is on the result slot. The vanilla
   `recipeIndex` of `HoverOverCraftingItemButton` is the caller's index; the mapping from the shown recipe to it is assumed, not
   checked against a live click. The `CraftGate` fields are filled by the caller (none of this runs live yet).
5. **`TryAllowingToCraftRecipe` (flag6)** is the caller's `allowed_to_craft`: its inventory moves are not ported here.
6. **Quick craft from the gamepad (9c2)** has its record builder (`craft_quick_record`); the 9c2 `LinkCommandOut.quick_craft` is not
   yet wired to it (the 9c-page caller does that). The record always declines natively, so the managed quick code runs.
7. **Hand-derived fixtures.** The craft record fixtures (20 recipes, both buttons) are derived by hand from the word layout and the
   vanilla click; the 8d6 tests are recipe-list tests, not record fixtures.

**Handoff to 9f1 and the gamepad pages**
- Kinds 11 and 12 have senders (`senders.rs`) and out events (`CraftingPanelOut.craft`, `ReforgeOut`). Only `CommandQueue` (kinds 2-10
  in 9e1, now 11-12 too) and the per-tick fill remain for the live wiring (9f1).
- For the live wiring: build `CraftWord` from the clocks (`stack_split`, `super_fast_stack`, `stack_delay`, `shift_held`,
  `craft_from_nearby`, `pending`), build `CraftGate` from the client state, and call `craft_from_out` / `reforge_from_out` after the
  panels run. `ReforgeState` lives in the inventory's client state.
- Open for the user: none new. Item 1 of the 9c2 status (the quick bit) is answered by the approved bit; the native quick placement
  (GetItem) is not ported and declines.

## 9f1 status (2026-12-17)

Code commit: 66296a3 (`Plan 71 9f1: triggers to input words, UI feeds, TRS_INPUT harness`). Compile-only gate: `cargo build --release --workspace` finished, `tools/build-server.sh` and `tools/build-host.sh` both 0 errors (warnings only). Nothing was run as a probe, oracle or play test.

**Files**
- `rust/crates/trs_input/src/controls.rs` (new): `TriggersSet.CopyInto` and `CopyIntoDuringChat` (TriggersSet.cs 782-927) as `controls_from_triggers` and `controls_from_triggers_during_chat`, over the caller-carried `PlayerControls` (the Player control fields and the release holders). `ControlsCtx` carries the mouse-interface flag, stress ball, navigator context, hotbar hold time, tool mode and the smart options. `reset_controls` is ResetControls (Player.cs 29306, called at 24959). `just_became_true` is Utils.JustBecameTrue (Utils.cs 1253). The words are the `IN_*` controls, the `REQ_*` edges and readings (as SimInput.Capture reads them), the mouse world, and the selected item from the caller.
- `rust/crates/terraria_rs/src/sim/input.rs`: `REQ_MOUSE_INTERFACE` (bit 17) and `REQ_BLOCK_MOUSE` (bit 18), approved as D10 on 2026-12-17, with accessors and a test that they are free of every other bit. No other bit was added.
- `csharp/common/PortDiag/SimInput.cs`: `Capture` sets bits 17 and 18 for the local player from `Player.mouseInterface` and `Main.blockMouse` (read only).
- `rust/crates/trs_input/src/input_state.rs`: `InputEnv.block_mouse`. `rust/crates/trs_input/Cargo.toml`: `terraria_rs` path dependency (no cycle). `rust/Cargo.lock` updated for that edge.
- `rust/crates/trs_client/src/input_feed.rs` (new): `draw_input`, `radial_input`, `banner_input`, `cursor_inputs`, `ui_mouse_position`, `to_screen_position`. Player-owned values come in as parameters.
- `rust/crates/trs_client/src/input_harness.rs` (new) and `main.rs`: `TRS_INPUT=1` runs the collector, `run_input_tick` and the controls per frame, and prints one dump line per frame in the T1 probe format. `TRS_INPUT_PROFILES=dir` loads a copy of `input profiles.json`, `TRS_INPUT_RECORD=path` writes the raw script, `TRS_INPUT_WORDS=1` appends the words. The keyboard handler stays the default path.

**Tests** (run with the bounded timeout)
- `cargo test --release --lib -p trs_input`: 449 passed, 0 failed, 1 ignored. Controls tests: 19 `#[test]` functions in `controls.rs`, including the five T1 scripts with 3 ticks each and hand-derived words.
- `cargo test --release --lib -p trs_client`: 151 passed, 0 failed (input harness and feed tests: 9 passed).
- `cargo test --release --lib -p terraria_rs sim::input`: 6 passed (bits touched).
- Two harness failures were fixed in this sub-step. The row test started at tick 3; it now starts at tick 0. The script 1 tick-1 `mode` differs because the window's first mouse move from (0,0) sets mouse mode at tick 0, which the replay does not do; that tick now compares the non-mode fields only, and ticks 2 and 3 match the replay lines exactly.
- A controls bug found in review: `reset_controls` was missing before each non-chat `CopyInto` (script 2 carried `controlUseItem` into tick 3). Fixed in the words runner and documented in the module.

**Caller inputs and outputs**
- In: `InputState`, `InputEnv`, `TriggersPack`, `PlayerControls`, `ControlsCtx`. The caller fills the navigator context (game menu, options window, player inventory, NPC talk, dpad movekeys) and the screen and player facts. The harness gets the navigator's chest and sign edit flags as false (gap 4 below).
- Out: `PlayerInput` (controls and requests words), `PlayerControls` (carried to the next tick, with `release_dash` and `release_loadout` for the sim to apply).

**Not run** (all owed; each waits for the user's go)
- T1 probe `InputProbe`: not compiled or run; no vanilla dump of the five scripts. The comparison is the 9a4b and 9a5 check owed at this checkpoint.
- T2 `FnaProbe`: not run; the FNA facts are from the source read only.
- Words-equal-`Capture` check: the words from `controls_from_triggers` are not compared with `SimInput.Capture` in a live run.
- C# probe builds (`build-input-probe.sh`, `build-fna-probe.sh`, `build-input-profile-probe.sh`, `build-ui-link-probe.sh`, `gen-input-tables.sh`): not run.
- Live `TRS_INPUT=1` window run: not run; a play test is the user's.
- `write_rust_dumps` (ignored test): not run.

### 9f1 checkpoint summary

**Open decisions and gaps still owed from earlier statuses**
1. Sim-side consumers do not exist yet for `REQ_QUICK_BUFF`, `REQ_LOADOUT_*`, the next/previous loadout edges, `release_dash` and the stress ball. The client sets the bits; no gameplay effect until the sim reads them (step 9 sim work, or the player module).
2. `SelectedItemState` is not ported (9a8). `selected_item` comes from the caller.
3. Light readings are not in the words yet.
4. Navigator chest and sign edit flags are false in the harness (not in `InputEnv`).
5. `RawMouseScale` is fixed at 1.0.
6. Text input (9b2): the astral character count (gap 4 of 9b2) matters only at 100 entries.
7. One tick per frame in the harness; a frame with several ticks is not modelled.
8. Duplicate `SelectionRadial` type (trs_ui and trs_input); the harness test builds the trs_ui struct literally.
9. Kind 7 (`HIDE_TOGGLE`) is not routed (9e2 gap 1).
10. Gap 5 from 9e1: how consumed release flags return from the sim (9e2 open question a). Still open.
11. Per-hovered-tick records (9e2 gap 6): the cost is open; reconsider if the 9f1 check shows an effect.
12. Dresser commit (9e3 gap 1 and 2): the caller's click bits are not checked against the selector.
13. Kind 21 slider fraction and kind 22 slot stack: unchanged from 9e2.
14. Save timing of `input profiles.json` moves to 9f2 by default (9d1 gap 2).

**Open decisions**
- Save timing of `input profiles.json` (9d1 gap 2): default is 9f2.
- Gap 5 consumption (9e1/9e2 open question a) and gap 6 records (9e2 open question b): the user decides.

**Probes and checks waiting for the user's go** (all run in a scratch folder, never with the real saves or the real profile file)
- T1 (keyboard, mouse, mixed, sticks, pad): `tools/build-input-probe.sh`, then run per its header with `INPUT_SCRIPT=tools/input-check/script1_keyboard.tsv` (and script2 to script5). Rust side: `TRS_INPUT_DUMP_DIR=<dir> cargo test --release --lib -p trs_input -- --ignored write_rust_dumps`. Compare: `python3 tools/input-check.py <rust dump> <vanilla dump>`.
- T2 (FNA behaviour): `tools/build-fna-probe.sh`, then the run recipe in its header.
- T3 (UI link): `tools/build-ui-link-probe.sh`, with `UI_LINK_SCRIPT=csharp/spike/headless/ui_link_script.tsv`.
- T4 (input profiles): `tools/build-input-profile-probe.sh`, with `INPUT_PROFILE` and `INPUT_PROFILE_OUT` set to copies in a temp dir.
- Input tables: `tools/gen-input-tables.sh`.
- Live: `TRS_INPUT=1 cargo run --release -p trs_client` (play test, user's).

**Vanilla difference list so far**
- Steam Deck branches folded to their 1.0 values (D3): `releaseInventory` is always cleared; `CanDoSimulatedClickAction` is always true in 1.0.
- Quick buff, loadouts and `releaseDash` are set as request bits and have no sim effect yet (gap 1), so the gameplay difference is the missing sim side, not the words.
- `SelectedItemState` and light readings come from the caller (gaps 2 and 3).
- Navigator chest and sign edit flags are false in the harness (gap 4); the chest and sign cases of the navigator are not covered by the live path yet.
- Mouse wheel and `RawMouseScale` fixed at 1.0 (gap 5).
- The mode fields of script 1 tick 1 differ from the replay only where the window's first mouse move sets mouse mode; the replay has no such move (harness note above).
- Everything else in the word layout is the vanilla branch as cited in `controls.rs`, not yet compared with vanilla output.

## Answers at the 9f1 checkpoint (user, 2026-12-17)
1. **Run the probes now, then the pages.** T1 (input), T2 (FNA), T3 (UI link), T4 (profile), the `input-raw` idempotency copy test, the words-equal-`SimInput.Capture` check and `gen-input-tables.sh`: all on scratch copies only (never the real saves, the sandbox originals or the real `input profiles.json`). Differences are fixed by Haiku agents (ask before Sonnet/Opus). Then 9c4a..9c8b and 9f2 back to back. The live `TRS_INPUT=1` run stays the user's play test.
2. **Hover records: "only when it acts".** The slot click router sends a record only when the handler would act (a click or a held button), not on every hovered tick (changes 9e1 gap 6; a vanilla-behaviour-neutral change: the sim ignores records that would not act).
3. **Lock-on crash: "Don't crash".** The non-crash at `LockOnHelper.cs` 168 stays, recorded as a VANILLA DIFFERENCE (vanilla throws a NullReferenceException there).
4. **Approve all:** profiles are saved on vanilla's timing (9f2); quick craft stays managed until 10b; the dresser gets an explicit commit event (a `trs_ui` change: `DresserOut`); the consumed mouse-release flags reach the client clocks as the coordinator decides below; the listed differences are accepted: Steam Deck branches folded (D3), `Vector2.Normalize` last bit, a non-BMP char counts once in the text buffer, `RawMouseScale` fixed at 1.0, initial mouse position (0,0), wheel rounding, request bits with no sim consumer yet (quick buff, loadouts, `releaseDash`, stress ball).
- **Coordinator decision (delegated by the user): consumed release flags.** The client owns `mouseLeftRelease`/`mouseRightRelease` (Main.cs 1764/1766) and clears them itself at the points vanilla clears them (when a click handler acts); no write-back from the sim. Rationale: the clocks are client-kept UI state (decision 128); the sim sees only the records the client decided to send, so there is nothing to feed back.

## Probe run B status (2026-12-17)

Probes T2, T3, T4 and the reflection cross-check (`gen-input-tables.sh`) were run on scratch copies only, with the game's own
Mono host (`runtime/Terraria.bin.x86_64`, copied to a scratch folder under the probe's name, the `gen-culture-collation.sh`
pattern) and `SDL_VIDEO_DRIVER=offscreen` (SDL3's variable name; the dummy video driver has no GPU, so FNA3D fails there).
Code commit d6d6d81 (explicit paths). This status: a second commit. No snapshot, no input bit, no CALL op, no command kind.
Not touched: the real saves, the sandbox originals and the real `input profiles.json` (only a read-only copy was used; the
original's SHA-256 is unchanged). T1 (`InputProbe.cs`, the rewriter, `input-check.py`) was left to the other probe agent.

**Results**

| Check | Result | Fix |
|---|---|---|
| `gen-input-tables.sh` (reflection of `Keys`, `Buttons`, `ButtonState`) | match: 160 keys, 31 buttons, 2 states | none |
| `gen-input-tables.sh` (reflection of the SDL keycode map `INTERNAL_keyMap`, added this run) | MISMATCH: 4 entries (source 130, DLL 129): SDLK_LESS and SDLK_MUTE absent in the DLL; SDLK_KP_PERIOD is OemPeriod (source: Decimal); SDLK_KP_DECIMAL is Decimal (missing in source) | `gen-input-tables.py` applies the DLL's four entries on top of the source (`DLL_KEYMAP_REMOVE`, `DLL_KEYMAP_SET`); `xna_gen.rs` regenerated; `xna.rs` tests updated (129 entries; the four DLL checks) |
| T2 FNA probe, keycode layout | 50 agree; 5 differ (below) | see below |
| T2 FNA probe, scancode layout | same as keycode except the azerty row (Q, agrees) | none (D2: keycode mode only) |
| T2 wheel | MISMATCH: each event adds `(int)y * 120` (1 -> 120, 0.5 -> 0, 2.5 -> 240, -0.5 -> 0) | `trs_platform/src/input.rs` truncates per event; its test replaced (fractions add nothing) |
| T2 trigger (raw 3000, 6000, 16384) | first run differed; the cause was the probe: SDL maps a joystick trigger axis v to (v + 32768) / 2 before FNA reads it | probe source fixed; agrees. `trs_platform` reads SDL gamepad axes, so no change |
| T2 stick direction bit (raw 9830, 13000, 14000) | agrees (double dead zone as read) | probe rows added |
| T2 key repeat, focus loss, focus regain, second pad slot, dead zones | agree (format-only mismatches fixed in the probe: text `U+0008`, `none`) | none |
| T3 UI link (17 ticks) | after the fix, identical 17 lines to vanilla (`csharp/spike/headless/ui_link_vanilla.txt`) | see below |
| T4 profiles, init dump | identical: 3372 lines (SELECTED, PROFILE, BINDING init, ORIGINAL, LOADED) | Rust `write_profile_dump` (ignored) added |
| T4 load then save | byte-equal: vanilla save = Rust save = the original copy | none |

**T2 rows still "differs" and why**
- `key less_iso_key` (SDLK_LESS): the source read says OemBackslash, the installed DLL says none. The DLL is the truth (vanilla
  runs it); the table now follows the DLL, so the row stays as a record of the revision difference.
- `wheel y=0.5, y=-0.5, y=2.5`: the float model of the source read (`y * 120`) is wrong for this DLL; the measured per-event
  integer is the truth and is now the port's rule. This is a vanilla-matching fix, not a vanilla difference.
- `trigger` rows: resolved (probe source, see the table).

**Measured facts recorded:** `rust/crates/trs_input/src/fna_facts.md`, section "Measured on the installed DLL (probe run B,
2026-12-17)". The installed FNA.dll is not exactly revision ee5f78d in its keycode map (four entries). Other sections of the
file (the source read) are unchanged except the two lines the DLL changed.

**Not measured, and why**
- Big-button vendor/product pair (0x045e, 0x02a0): the virtual pad's mapping has no misc1 entry, so Misc1 cannot be pressed on
  it. Needs a real pad with the Misc1 button (the user's go). Open.
- Key repeat rate: not measurable with synthetic events (as before).
- Focus loss with SDL's own key-up events: the synthetic probe injects FOCUS_LOST without key-up events. Whether SDL3 sends
  key-up events on focus loss is believed (SDL resets the keyboard on focus loss) but was not verified here. If it does, keys
  are released by SDL before FNA sees them. Real-window check: the user's.
- Keyboard scancode table (D2): not generated; the scancode layout was measured for the azerty row only.

**Vanilla differences:** none introduced. The keycode table, the wheel and the probe fixes bring the port to the installed DLL's
behaviour. The wheel now truncates each event's y: a smooth wheel scrolls in whole notches as on this FNA build, so the
"scroll wheel units" entry of "Expected engine-design differences" (plan 71) is no longer a difference from this DLL. The
note in 9b1 gap 4 is superseded by this section.

**Probe script changes (for the next run)**
- `tools/gen-input-tables.sh`: runs the probe under the staged Mono host (no `mono` on PATH).
- `tools/build-ui-link-probe.sh`: adds `UiLayoutProbe.cs` (`DrawRecordProbe.cs` calls it).
- `tools/build-input-profile-probe.sh`: adds `DrawRecordProbe.cs` and `UiLayoutProbe.cs`.
- Both UI link and profile probes: the entry point now sets the assembly resolver before any code that uses `Terraria.Main`
  is JIT-compiled (the same fix as `DrawRecordProbe.cs`); the `Main` name clash is qualified.
- The run folder: copy `reports/tmp-8/run-hud` (or any folder with the game's references, `ReLogic` and the embedded libraries),
  then put the probe's `Terraria.exe` in it; the Mono host reads the exe named like its own base name.

**Caller inputs and outputs (unchanged):** `keys_from_sdl_keycode` (now with the DLL table), `RawInputCollector::push` /
`snapshot` (wheel per event), `trs_input::player_input_profiles` (unchanged; the dump test is new), `link_replay` (unchanged
format; the checked-in script now declares `invisible=1`).

**Open questions for the user**
1. Confirm the installed FNA.dll is the one to follow for the keycode map (the four entries). This run assumed yes (vanilla runs it).
2. Big-button and Misc1: a real pad test on the user's machine (vendor 0x045e, product 0x02a0 only).
3. Real-window focus loss: do the held keys release (SDL key-up on focus loss)? The collector keeps FNA's rule either way.

**Handoff:** 9c4a..9c8b (the pages) can use `link_replay` with the checked-in script and `ui_link_vanilla.txt` as their T3 capture
(add their fixture to `UiLinkProbe.cs` and the vanilla lines to a new capture). The next input probe runs are T1 (other agent).

## Probe run A status (2026-12-17)

Scope: the `input-raw` idempotency test, T1 (the raw-input probe on the five `tools/input-check` scripts) and the
words-equal-`SimInput.Capture` check. Everything ran on scratch copies (a copy of `host/`, `server/`, `csharp/`, `tools/` under
the agent's scratch folder; the rewriter applied there only). Never the real `server/` or `host/`, the real saves, the sandbox
or the user's `input profiles.json`. Code commits: 31553aa (probe and replay fixes, T1), d4d4384 (words per tick). This section
is the second commit.

**Results**

| Check | Result |
|---|---|
| `input-raw` idempotency, host copy | apply 1: 8 hooks in 2 files; apply 2: "already present", 0 hooks; `diff -r` after apply 1 and after apply 2 identical; dry run 3: already present. PASS |
| `input-raw` idempotency, server copy | same counts; apply 2 identical (`diff -r`); dry run 3 already present. PASS |
| T1 script 1, keyboard (gameplay) | match: 10 ticks, 190 fields |
| T1 script 2, mouse | match: 10 ticks, 190 fields |
| T1 script 3, mixed | match: 10 ticks, 190 fields |
| T1 script 4, sticks | match: 12 ticks, 228 fields |
| T1 script 5, pad (gameplay run, A locked) | match: 8 ticks, 152 fields |
| T1 script 5, pad (UI run, A locked, UILinkPointNavigator.Available) | match: 8 ticks, 152 fields |
| Words equal to `SimInput.Capture`, the same six runs | match on all six (10, 10, 10, 12, 8, 8 ticks; 1 field each) |
| Not run | the live `TRS_INPUT=1` window run (the user's play test); T2, T3, T4 (the other agent); `gen-input-tables` |

The `tick 1 mode` note of 9f1 (window's first mouse move) no longer shows: `mode`, `cursor`, `pmouse` and the rest of the vanilla
tail match on every tick of script 1. The `trs_client` harness test still compares tick 1 without `mode`; it can be tightened.

**Commands** (scratch folder `.../scratchpad/probeA`)
- Rewriter: `dotnet reports/rewriter-bin/rewriter.exe --rsp <scratch refs-host.rsp> --mode input-raw [--apply]`, the rsp being
  `build-host/refs.rsp` with the migration root replaced by the scratch root, so the tool only sees the copy. Second apply: the
  two methods print "hooks already present"; the wording "applied: 0 hook(s)" is cosmetic.
- Probe build: `tools/build-input-probe.sh` with `REF_ROOT`, `MIG_ROOT` and `OUT` pointed at the scratch copies (a new file,
  the real script untouched). `csc exit=0 errors=0`.
- Probe run: the launcher and the exe renamed to match (`InputProbe.bin.x86_64`, `InputProbe.exe`, as `run-fna.sh` does), the
  runtime folder linked except `Terraria.exe`, `Terraria.exe.config` copied (its dllmap points at the cargo output), env
  `SDL_VIDEODRIVER=offscreen SDL_AUDIODRIVER=dummy MONO_IOMAP=all`, `INPUT_SCRIPT=<tsv>`, `INPUT_LOCKS=A` for script 5,
  `INPUT_UI_LINK=1` for the UI run, `timeout 100`.
- Rust dumps: `cargo test --release --lib -p trs_input -- --ignored write_rust_dumps` with `TRS_INPUT_DUMP_DIR=<scratch>`; it
  writes `scriptN.rust.dump`, `script5_gameplay.rust.dump`, `script5_ui.rust.dump` and the `*.words.rust.dump` files.
- Compare: `python3 tools/input-check.py <rust dump> <vanilla dump>`, exit 0 on each of the twelve pairs (six raw, six words).

**Fixes made** (each found by a first difference, decided from the C#)
1. `csharp/spike/headless/InputProbe.cs` did not compile (`Main` resolved to the probe's own entry method; `Buttons.None` does
   not exist). Fixed, 31553aa.
2. Probe state, not in the Rust: `Main.gameMenu` starts `true` (Main.cs 1945), so the keyboard read the KeyboardUI bindings
   (Space is MouseLeft there; script 1 ticks 7-8 differed). The probe now sets the replay state: `gameMenu` off, local player
   centre 400,300 with a fresh `Player`, `Main.ChromaPainter` an empty instance (`PressKey` is empty, ChromaHotkeyPainter.cs
   248-250; its ctor starts the RGB SDK), `Main.GameViewMatrix` with an 800x600 viewport override and no device (identity zoom;
   the pad path read it and threw), `INPUT_LOCKS` into `_buttonsLocked`, `INPUT_UI_LINK` opens the inventory. 31553aa.
3. Probe dump, not the game: `TriggerBits` looked each trigger up as a property by name, and `DpadSnap1` has no property
   (it is `DpadMouseSnap1`, TriggersSet.cs 583-591), so that bit was always 0. The probe reads `KeyStatus` now and prints `x`
   for a name missing from it. 31553aa.
4. Rust raw part, not the game: the vanilla `padbuttons` includes the bits FNA's `GamePadState` constructor derives from the
   sticks (above each dead zone in each direction) and the triggers (above `GamePad.TriggerThreshold`) (FNA
   `src_Input_GamePadState.cs`, read in the scratch copy of the FNA source). The Rust dump now adds those bits with
   `stick_and_trigger_bits` and `button_name`. Four unit-test expectations of `replay.rs` (`format_sorts...`, script 4 ticks 1-3)
   were written without them and are updated. 31553aa.
5. Negative zero, not the game: `0 * -1` in PlayerInput.cs 1054-1055 gives -0, which Mono's `F3` prints as `0.000` (the vanilla
   side); the Rust dump printed `-0.000`. The Rust formatter now prints `0.000`, and the test constants were updated. 31553aa.
6. `write_rust_dumps` wrote scripts 1-4 only; it writes script 5 (gameplay and UI runs) now. 31553aa.
7. Words: `run_words_with` (replay.rs) runs `controls_from_triggers` per tick with the start-up tool mode (`WiresUI.Settings.ToolMode`
   is `Red`, WiresUI.cs 23) and the navigator context of the run (`Main.playerInventory` on the UI run, the profile's dpad
   movekeys). The probe runs `ResetControls` and `CopyInto` on the local player, then `SimInput.Capture` with the Script source.
   Without the navigator context the UI run showed `IN_GAMEPAD_IDLE` where vanilla had none. d4d4384.

No vanilla difference was found and none was accepted. No constant, bit, CALL op, command kind, snapshot or input bit changed.

**Gaps and open points**
1. The words check does not cover the light readings (`DarkKnown`, `DarkSafe`, the Companion Cube and the wing light), which
   only the Local source produces and the Rust words do not have yet (9f1 gap 3). The probe uses the Script source so that
   the rest is compared.
2. Between `CopyInto` and `Capture`, vanilla's `Update_ReadInput` changes some controls (map fullscreen, hover, the chat and
   sign cases). The probe runs neither; no script in the set reaches those branches.
3. The start-up tool mode (Red) is a value in the words runner, and the `ControlsCtx` unit-test helper `words_of` keeps the
   default (0). Both are correct for their purpose; a test of the tool-mode bits is not in the set.
4. Probe runner: with the exe named `Terraria.exe` the launcher ran the game's own entry (`LinuxLaunch`, Program.RunGame; the
   game's crash log appended) and the probe's `Main` never ran. Renaming the launcher and the exe like `run-fna.sh` fixed it.
   The cause was not found. `tools/ui-inworld-run.sh` and the headers of the other probe builds use the `Terraria.exe` name and
   may hit the same problem.
5. `runtime/libterraria_rs.so` is stale (ABI 38, built Dec 2; the host expects 39). The probe is correct only through the
   dllmap of `Terraria.exe.config` to the cargo output (rust/target, built with trs_input).
6. The Rust dumps were made from a scratch copy of the committed tree (`git archive HEAD rust`) plus `replay.rs`, because the
   working tree has other agents' uncommitted changes (`xna.rs`, `xna_gen.rs`, `trs_platform/src/input.rs`). The real
   `cargo test` was not run on the real tree.
7. Side effect, reverted: the first probe run appended a line block to `runtime/client-crashlog.txt` through a symlink; the
   file was restored to its 646 lines (the entries before this session's runs). No other runtime file changed.
8. The `trs_client` harness still special-cases tick 1 (see the table note).

**Tests run:** `timeout 300 cargo test --release --lib -p trs_input` (scratch tree): 449 passed, 0 failed, 1 ignored; the
ignored `write_rust_dumps` passed when run with `TRS_INPUT_DUMP_DIR`. The probe build: `csc` 0 errors (715 warnings, all
pre-existing). No process left running (pgrep clean).

**Handoff:** the T1 and words checks are done for the six replay runs. Next: the live `TRS_INPUT=1` play test (the user's), and
the gaps above: the light bits and the non-words parts of `Update_ReadInput` once a probe run needs them.

## 9e follow-ups status (2026-12-17)

Code commit 9b80b09 (explicit paths). This status: a second commit. Scope: the two 9e follow-ups of the 9f1 checkpoint answers
(item 2: records only when the handler acts; item 4: the dresser's explicit commit). No snapshot change, no kind layout change
(kind 18 reuses the existing word packer), no new input bit, no CALL op, no command kind, no new dependency. `trs_input` not touched.

**Files**
- `rust/crates/trs_client/src/click_router.rs`: `route_slot` rewritten to push a record only when the C# branch would act.
  New private helper `right_flags`. Doc comments updated. The sort button and `ClickClocks` are unchanged.
- `rust/crates/trs_client/src/senders.rs`: `dresser_from_out` reads the frame's `DresserEvent::Commit` (first one wins); the
  markers are no longer read. Existing kind 18 test frames carry their commit event; one new test (`kind_18_reads_only_the_explicit_commit_not_the_markers`).
- `rust/crates/trs_ui/src/dresser_window.rs`: new `DresserCommit { Save, Cancel, Sample }` and `DresserEvent::Commit(DresserCommit)`.
  `save_clothes_window` pushes `Commit(Save)` (after `Sound(SOUND_SAVE)`, before `CloseWindow`); `cancel_clothes_window` pushes
  `Commit(Cancel)` (first, when the window was open).
- `rust/crates/trs_ui/src/dresser_window_b.rs`: `voice_sample` pushes `Commit(Sample)` before `PlayVoiceSample`. Import and
  test assertions added.

**Rule now in `route_slot` (vanilla lines it follows)**
- Pending actions: nothing (`LeftClick` 894 and `RightClick` 1614-1621 return before any branch).
- Left: only on the press edge (`mouseLeft && mouseLeftRelease`, `LeftClick` 894). Edge with cursor 3 and a favouritable item:
  kind A. Edge with cursor 6: kind D. Edge with cursor 2: nothing (chat). Otherwise kind B. A held button pushes nothing.
- Right: only with the button held and `itemAnimation` zero (`RightClick` 1617-1638). The release-gated branches (openable bag,
  swap, equipment) push only on the release edge (`mouseRightRelease`): equipment gives kind E; bag and swap give kind C and then
  clear `mouseRightRelease` (`TryOpenContainer` 1780, `AfterItemSwap` 1986). The plain pickup gives kind C when the split gate
  is open (`stackSplit <= 1`, `RightClick` 1678) and the slot holds an item (`stack > 0`).
- Left never clears `mouseLeftRelease` in the router: vanilla's `LeftClick` does not write it (the only writes in `ItemSlot.cs`
  are 1780, 1986 and 4226, the grapple and misc toggles, none in `LeftClick`). This is the "clear where vanilla clears" rule.

**Tests (all run, all pass)**
- `cargo build --release --workspace`: finished, no errors, no warnings in the touched files.
- `timeout 100 cargo test --release --lib -p trs_client`: 156 passed, 0 failed (151 before; +5: the kind 18 commit test and four
  click-router tests).
- `timeout 100 cargo test --release --lib -p trs_ui`: 1180 passed, 0 failed.
- `click_router`: a hovered slot with no button for 30 ticks pushes nothing; pending pushes nothing; one left press is one record
  and the next held tick is not a new press; the swap click clears `mouseRightRelease` and a held button after it does nothing;
  the bag click follows the same shape; the stack split: cooldown 30 and 2 push nothing, 1 pushes one record per held tick, an
  empty slot never pushes. The old per-tick expectations (chat click, plain press, favourite held, equipment, right click) are
  updated to the new counts. The right-click test uses `stackSplit` 1 (the gate open); with 7 it would push nothing now.
- `dresser`: `Save`, `Cancel`, `Sample` each give their selector; the markers without a commit give nothing; the first commit of
  a frame wins; `PlayVoiceSample` alone gives nothing. Save and cancel frame equality tests now include the commit event.

**What was NOT run:** no live driver against the sim or the oracle, no probes, no batteries, no game, no hash checks (compile-only,
per the brief). No C# build (no C# or rewriter change). No caller of `route_slot` exists yet (the live harness does not route
clicks), so the change is exercised only by the unit tests.

**Gaps and differences**
1. **`newAndShiny` is cleared every hovered tick in vanilla, and gating breaks that.** `ItemSlot.LeftClick` 893 and
   `RightClick` 1621 set `inv[slot].newAndShiny = false` on every call, and `Handle` calls both every frame. `MouseHover` does not
   clear it (grep: no other `newAndShiny = false` in `ItemSlot.cs`). Now a new item keeps its sparkle while hovered until a click
   (a click record clears it: the sim runs `LeftClick`/`RightClick` before the branch test; a pending return skips it). This is a
   visible vanilla difference (the "new" sparkle). Options for the user: (a) a hover-only clear record (a new kind: needs
   approval), (b) a client-kept mirror of `newAndShiny` written into the snapshot (snapshot bump, needs approval), (c) accept the
   sparkle staying until a click. Not decided here.
2. **Mouse-release clear on the bag and swap is decided at push time.** `TryOpenContainer` clears `mouseRightRelease` only when
   the bag opens (`flag`); the router clears it when it pushes kind C for the bag. A bag whose grant fails would differ. The sim
   result does not come back (no write-back, decision 4 of the coordinator). Low risk; to check with the bag grant rules in 9f1 or later.
3. **`itemTime` (LeftClick 898) is passed in `RouteInput` but not used by the router.** Vanilla returns on the edge when `itemTime != 0`.
   Unchanged from 9e1 (the sim decides it on kind B). Not touched here.
4. **DONE stack split.** The kind C records now carry the gate-open clock only. The sim returns the new `stackSplit` in DONE
   (`u56_slot.rs` header); the caller must take it back into `StackSplitClocks` (`refresh_cooldown` is the client's mirror). No
   caller exists yet; it belongs with the live click driver (9f1 gap 11).
5. **Dresser: one commit per frame.** `dresser_from_out` gives the first commit; a second commit in one frame is not sent (9e3
   gap 2, unchanged). `Commit(Sample)` is pushed by the voice box and the pitch drag only, as vanilla's `PlayVoiceSample`.
6. **Gap 5 of 9e1 (in-frame consumption) is still open for left clicks.** Vanilla's left branch does not consume the left release in
   `ItemSlot`, so the sim's left click is not expected to write back. The sort button still consumes it (`ClickClocks::consume_left`).

**Vanilla differences:** the sparkle (gap 1) is the one visible change this makes, and it is not decided. Everything else is the
sim's branch result on the records the router sends: a record that would not act is no longer sent, so the sim sees no
difference on those ticks.

**Open questions:** (a) gap 1: how the hover clears `newAndShiny` (options above); (b) gap 2: whether the bag clear at push time
is accepted until the bag grant result can come back.

**Handoff to 9f1 follow-up and the live click driver**
- Per tick: `route_inventory_sort` (before the slots), then `route_slot` for the hovered slot, then the queue `fill`. Call
  `router.clocks.end_draw(mouse_left, mouse_right)` at the end of the draw and `pause()` on pause, as the 9e1 handoff says.
- Take the DONE `stackSplit` of kind C back into `StackSplitClocks` (gap 4).
- Decide gap 1 before the live `TRS_INPUT=1` click run is trusted for the sparkle.

## Open decision for the close-out (coordinator, 2026-12-17): new-item sparkle
Gating click records to "only when it acts" (user answer 2, 9f1 checkpoint) means vanilla's per-hovered-tick `inv[slot].newAndShiny = false` (ItemSlot.cs 893, 1621; written by `LeftClick`/`RightClick`) no longer happens on hover: a new item keeps its sparkle while hovered until a click. Options: (a) accept the difference, (b) a hover-clear record (a new command kind: needs approval), (c) a snapshot mirror (a bump: needs approval). NOT decided; built as (a) for now. Ask the user at the step 9 close-out. Does not block the page sub-steps.

## 9c4a status (2026-12-17)

Code commit (explicit paths; the hash is in the report). This status: a second commit. Scope as the split row 9c4a: the link
pages 0 inventory, 1 coins, 2 ammo and 3 armor of `pristine/Terraria/Initializers/UILinksInitializer.cs` 199-659 (the
`Load` blocks: points, neighbours, `PageOnLeft/Right`, `IsValidEvent`, `UpdateEvent`, the registration). No vanilla change,
no snapshot, no input bit, no CALL op, no command kind, no dependency (std and workspace crates only). `pristine/` not
edited. FNA not read (not needed). No C# built (the probe is written, not built or run); `trs_client`/`trs_ui` not touched
(the other agent's dresser and click router).

**Files**
- `rust/crates/trs_input/src/pages_inventory.rs` (new, about 1,100 lines with tests): `inventory_page`, `coins_page`,
  `ammo_page`, `armor_page` (builders taking `&LinkHost`), `inventory_update`, `coins_update`, `ammo_update`, `armor_update`
  (the `UpdateEvent` rewrites), `register_inventory_pages(nav, host)` (vanilla's order, `register_page(page, id, true)`),
  `PageEnv` (the test and replay environment: a `LinkHost` behind `LinkEnv::host`), the state script (`STATE_KEYS`,
  `apply_state`, `parse_page_script`, `run_page_script`), `dump_page` (the line format below), `write_pages_dump` (ignored).
- `rust/crates/trs_input/src/links_initializer.rs` (9c2 file, edited): `LinkFacts` gains nine fields, each with its C# read
  in the doc comment: `in_reforge_menu` (`Main.InReforgeMenu`), `journey_mode` (`Main.IsJourneyMode`),
  `creative_menu_blocked` (`CreativeUI.Blocked`), `equip_page` (`Main.EquipPage`), `settings_button_pushed_to_side`
  (`Main.IsSettingsButtonPushedToSide()`), `should_pvp_draw` (`Main.ShouldPVPDraw`), `should_team_select_draw`
  (`Main.ShouldTeamSelectDraw`), `has_space_for_controller_achievement_advisor` (`Main.HasSpaceForControllerAchievementAdvisor`),
  `extra_accessory_slots` (`Player.GetAmountOfExtraAccessorySlotsToShow()`). Nothing else changed.
- `rust/crates/trs_input/src/lib.rs`: the module line and a doc paragraph.
- `csharp/spike/headless/ui_link_pages_script.tsv` (new): the T3 page script (`header`, `init`, 23 `state` rows; the key list
  is in its header comment).
- `csharp/spike/headless/UiLinkProbe.cs` (edited, 9c1b file): `UI_LINK_PAGES_SCRIPT=<tsv>` selects `RunPages`: vanilla's
  `UILinksInitializer.Load()`, then per row the state keys, `UILinkPage.Update()` of pages 0-3, and the dump lines
  `[ui-pages] ...` (the same format as `dump_page`) and a read-back line `[ui-pages-readback] state=<name> ...` with what
  vanilla holds for every key. The existing `UI_LINK_SCRIPT` path is unchanged. The build script
  `tools/build-ui-link-probe.sh` already compiles this file (no change to the script).

**The design (what 9c4b-9c8 build on)**
- Builders read the caller's facts only at build time (page 3's settings side, cs 536, as `Load` does); the update
  handlers read `LinkFacts` and `Shortcuts` through `LinkEnv::host` on every call. The handlers copy the scalars they need
  into locals before they write the page, so no borrow of the host is held over a page write.
- Page layout: points keep their insertion order (`LinkMap::add`), so the dumps compare line by line with vanilla's
  Dictionary order (no removal exists in pristine, 9c1a). Positions are (0, 0) at `Load` (vanilla sets none).
- Rewrites are written in C# order and each matched arm writes only what C# writes (a non-matching `else if` leaves the
  previous value; the `InReforgeMenu` loop does not touch 40-49 outside it). Two cited quirks are kept: the page 3 trailing
  `Left = -3` on `base - 2` (cs 654) overrides a 1566 from `INFOACCCOUNT == 9` in the not-settings branch; and the
  page 0 `flag2` is false when the new crafting UI is visible (cs 259-261), so the chest rows are not written then.
- `register_inventory_pages` is the same `register_page` call a mod page uses; the page ids are `gamepad_ids_gen::page`
  constants; the point ids in the tables are C#'s literals with the cs cites (the generated `point` table names them too,
  but the builders are loops over ranges).

**Caller inputs and outputs**
- Inputs: `LinkFacts` (the nine new fields and the existing `chest`, `npc_shop`, `player_inventory`,
  `creative_menu_enabled`, `new_crafting_ui_visible`, `in_pip_banner`, `tile_entity`), `Shortcuts.builderacccount` and
  `infoacccount` (shared cell). Set `LinkHost::facts` before each navigator call; build the pages after `Load`'s facts
  are known (the settings side).
- Outputs: the `LinkMap`s and the four neighbours, `PageOnLeft/Right`, `DefaultPoint` (0, 50, 54, 100), `IsValid` (pages 1
  and 3: `playerInventory`, page 3 also `EquipPage == 0`; page 0: `playerInventory`; page 2: always valid, no event).
- Client-kept structs: none (the pages hold no state besides the `LinkMap`s and the navigator's registry).

**Tests (`timeout 100 cargo test --release --lib -p trs_input`: 474 passed, 0 failed, 4 ignored; 23 new in
`pages_inventory::tests`)**
- Initial structure: `point_counts_and_default_points` (56, 4, 4, 33 points; defaults 0, 50, 54, 100; `point_page`),
  `page_links_and_validity_at_load` (PageOnLeft/Right 9/2, 0/2, 0/8, 8/8), `initial_neighbours_equal_the_hand_derivation`
  (40 rows, each cited in the test by its C# block), `grid_row_zero_and_the_edges_follow_the_order_of_the_insertion`.
- Rewrites, page 0 (9 states): `page0_base_state_rewrites`, `page0_chest_open_rewrites`,
  `page0_chest_with_new_crafting_rewrites`, `page0_shop_open_rewrites`, `page0_reforge_rewrites_and_page_on_left`,
  `page0_journey_exit_is_311_on_row_forty` (with the blocked creative menu), `page0_display_doll_and_hat_rack_rows` (the
  doll's rounding by `Math.Round` ties-to-even, 5100-5108 with 5104 skipped by the rule), `page0_creative_menu_and_builder_accessories`.
- Rewrites, page 1 (6 states, `page1_coins_rewrites_and_valid`), page 2 (6 states, `page2_ammo_rewrites`).
- Rewrites, page 3 (8 states): `page3_base_rewrites`, `page3_settings_side_rewrites`,
  `page3_two_extra_slots_side_pvp_team_and_advisor` (num40 = 1 shift), `page3_one_extra_slot_info_six_and_advisor`,
  `page3_two_extra_slots_info_ten`, `page3_pvp_team_and_info_nine_ends_with_the_trailing_minus_one`,
  `page3_visibility_needs_the_inventory_and_no_equip_page`.
- Script: `page_script_parses_and_runs` (the checked-in TSV parses and runs; first line `init`),
  `page_script_rejects_bad_rows`.
- The expected values are derived by hand from the C# text; they are not checked against a vanilla dump yet (see Not run).

**Build:** `cargo build --release --workspace` (from `rust/`): finished, exit 0, no new warning in `trs_input`.

**Not run**
- The probe: `UiLinkProbe.cs` (the `RunPages` path) is not compiled and not run. `tools/build-ui-link-probe.sh` not run
  (the brief says no probes). The vanilla lines are not captured.
- The Rust dump: `write_pages_dump` (ignored) is written, not run. The comparison is: `UI_LINK_PAGES_SCRIPT=csharp/spike/headless/ui_link_pages_script.tsv`
  and the vanilla run's `[ui-pages] ` lines with the prefix removed, against `UI_LINK_PAGES_SCRIPT=... UI_LINK_PAGES_DUMP=<file>
  cargo test --release --lib -p trs_input -- --ignored write_pages_dump`, after the `[ui-pages-readback]` lines are removed.
- No C# build (no `tools/build-*.sh`), no oracle, no sweep.

**Gaps and open questions**
1. **The instruction texts of these pages are not built (a real gap for the gamepad bar, not for the links).** Vanilla sets
   `OnSpecialInteracts` on the page (the `Inventory` and `HotbarMinus/Plus` line for pages 0-3, cs 200, 399, 440, 480) and
   on the points: 0-49 the slot instructions for context 0 (cs 201-203), 50-53 context 1 (`value4`, cs 400), 54-57 context 2 (`value5`,
   cs 441), 100-119 and 120-129 the armor contexts (`value6` cs 481, `value7` cs 492), 300 the trash slot (context 6), 301, 302, 309, 310, 312-314 the
   `MouseLeft` text (cs 107 and the `MouseLeft` texts of 301 and 302). Their bodies need the `InstructionLookup` (`instructions.rs`), the slot items and `InputState`/`InputEnv`
   at the call (`item_slot_instructions::get_gamepad_instructions`, 9c3b). The page builders here do not register them; the
   caller's wiring (or a sub-step after 9c4c) adds them through `UILinkPoint::on_special_interacts` and `UILinkPage::on_special_interacts`.
   Until then the instruction bar is empty on these pages.
2. **Probe setters for the computed state.** Vanilla holds several values the probe cannot set through a public member:
   `creative_blocked` (`CreativeUI.Blocked`, a computed getter), `in_pip` (`PipsCurrentPage`), `tile` (the tile entity
   anchor), `extra` (demon heart and master mode accessory rules), `advisor` (`AchievementAdvisor`), and `journey` (the
   `GameMode` setter writes only with a world file loaded). The probe leaves them and the read-back line shows the vanilla
   value; the probe run must reach them (a world file for journey, the anchor and accessory state for the others) before the
   comparison counts those rows.
3. `NewCraftingUI.Visible` is set by `NewCraftingUI.Open(true)` / `Close(true)` in the probe (the game's own calls, not
   checked at run time).
4. The Rust facts are a snapshot per call. Vanilla reads the live `Main` inside one `Update`; for these pages no handler
   writes a value another handler of the same pass reads (checked by reading the four blocks), so the snapshot is the same.
5. Re-entrancy (9c1a gap 2) and the settle timing (9c1b gap 1): no handler of pages 0-3 calls `ChangePoint` or `ChangePage`
   (the travel and swap paths are the defaults), so nothing is queued.
6. `UILinkPage.Update()` in the probe runs pages 0-3 in order each state row; the navigator runs only the current page. That
   is the point of the fixture (each page's rewrites on its own), not a vanilla navigator path.

**Vanilla differences:** none intended. The doll row's `Math.Round` (ties to even, cs 286-291 in the page 0 update) is kept.

**Handoff to the next sub-step (9c4b: pages 7 equipment, 8 tabs, 16 PVP, 17 info accessories, 18 builder accessories, 19 buffs, 20 display doll, 21 hat rack)**
- Copy the pattern of `pages_inventory.rs`: a builder `fn page(host: &LinkHost) -> UILinkPage` per page, an update
  function that copies the facts it reads into locals first, `register_*` in vanilla's order, and rows in the TSV
  (`csharp/spike/headless/ui_link_pages_script.tsv` format; add the keys the new page reads to `STATE_KEYS` and to
  `apply_state`, and the matching `ApplyState` case in `UiLinkProbe.cs`).
- Add the new facts to `LinkFacts` with the C# read in each doc comment (pages 17 and 18 read `INFOACCCOUNT` and
  `BUILDERACCCOUNT` through `Shortcuts`, which the host already shares).
- The instruction texts (gap 1) are still open: decide with 9c4c or the caller wiring, and say so in the 9c4b status.
- Page 20 (display doll, cs 1734-1780) and 21 (hat rack, cs 1965-2003) read `TileEntityKind` through the facts; the
  probe's `tile` key (gap 2) must be settable before their rows count.

## 9c4a2 status (2026-12-17)

Code commit 2aefa04 (explicit paths). This status: a second commit. Scope as the brief: the instruction texts of pages 0-3
(`UILinksInitializer.cs` 199-659: the page `OnSpecialInteracts` at cs 200, 399, 440, 480; the point texts: 0-49 context 0
(cs 201-203), 50-53 context 1 (cs 400-403), 54-57 context 2 (cs 441-444), 100-119 armour (`value6`, cs 481-490), 120-129 dye
(`value7`, cs 492-500), 300 trash (`value3`, the `ref` overload, context 6), 301, 302, 309, 310, 312-314 `MouseLeft` (cs 107
`value`); 311 has none). No vanilla change, no snapshot, no input bit, no CALL op, no command kind, no dependency. `pristine/`
not edited. No C# built or run.

**Files**
- `rust/crates/trs_input/src/pages_inventory_text.rs` (new, about 830 lines with tests): `TextEnv`, `SlotView` (the
  slot-items view, `ItemInstructionHost` and `SlotHost`), `ItemAction` (the recorded actions), the text functions
  (`inventory_line`, `mouse_left_text`, `command`, `slot_text`, `trash_text`, `inventory_point_text`, `armor_point_text`,
  `dye_point_text`), the four `attach_*_texts` and 17 tests.
- `rust/crates/trs_input/src/links_initializer.rs`: `SlotArray::Inventory` (new variant, the `player.inventory` array);
  `LinkFacts.demon_heart_accessory_shown` (`Main.LocalPlayer.CanDemonHeartAccessoryBeShown()`); `LinkHostOut.slot_effects`
  (the `SlotEffect`s of the texts, in order); `LinkHost.text: TextEnv`.
- `rust/crates/trs_input/src/pages_inventory.rs`: the four builders call their `attach_*_texts` before returning;
  `link_host` is `pub(crate)`.
- `rust/crates/trs_input/src/lib.rs`: the module line.

**The pattern (for 9c4b-9c8b)**
1. A builder ends with `attach_<page>_texts(&mut page)`: the page line `page.on_special_interacts(|_p, env| <line>(link_host(env)))`.
2. Each point with a C# `OnSpecialInteracts`: `page.link_map[id].on_special_interacts(...)`; the handler reads `p.id` (the key equals the ID on these pages).
3. The text bodies are functions of `&mut LinkHost`; they read `h.text` (the `lookup`, `kc` = ProfileGamepadUI, `triggers`, `slot_env`,
   `input_state`, `input_env`, `items`) and write `h.out.slot_effects`. Actions go to `h.text.items.actions`.
4. The lookup is `Option<Box<dyn InstructionLookup>>` set by the caller once on `LinkHost::text` (not a per-call `&dyn`:
   a borrow cannot live in the host struct shared by every handler type). A missing lookup panics with a message (tested).

**Caller inputs and outputs**
- Inputs: `text.lookup`, `text.kc` (the gamepad UI bindings), `text.triggers` (per tick), `text.items` (the view: `items`
  for `(array, slot)`, `single`, `trash`, `mouse`, `hide_visible`, `hide_misc`, `super_cart`, `chest`, `nav_page`, `banners`,
  `mouse_take_personal`, `client`, `alternate`), `text.slot_env`, `text.input_state`, `text.input_env` (the 9c3a/9c3b snapshots),
  `facts.demon_heart_accessory_shown`.
- Outputs: the text per handler; `out.slot_effects` (locks, reverts; the `CraftQuick` effect of the craft contexts is not
  reached on these pages); `text.items.actions` in vanilla's order (the caller performs them after the navigator call).

**Tests (`timeout 100 cargo test --release --lib -p trs_input`: 491 passed, 0 failed, 4 ignored; 474 before, 17 new in
`pages_inventory_text::tests`)**
- Page lines, state 1: pages 0-3 equal `[Inventory]: Close   [HotbarMinus]/[HotbarPlus]: Switch menu   ` (LegacyMisc 56 "Close",
  64 "Switch menu", checked against the JSON, `terraria-reference/decompiled/Terraria.Localization.Content.en-US.Legacy.json`).
- States 2-16 (`point_*`, `the_mouse_left_points_show_select`, `point_311_has_no_text`, `a_host_without_a_lookup_panics`):
  empty slot and empty mouse (cs 4389, 4414-4497 default: shift on and off); weapon with the radial binding and Equip
  (cs 3995-4045); the Grapple swap, lock and revert (cs 4038-4043); a consumable (Take, Take One); a full slot with the same
  type in the mouse (Place, Take One, Drop Item); the drop (cs 4053-4055, 4396); a coin on page 1 (context 1, no radial
  binding); an ammo slot on page 2 (context 2); trash (`ref` overload, Trash, cs 4348); the MouseLeft Select text of
  301, 302, 309, 310, 312-314; point 311 (none); armour 100 (Loadout Share); accessory 103 (Hide visuals, Loadout Share);
  dye 120 (Take, Hide visuals); the demon heart rule (108 moves to slot 9, context 10).
- The expected strings are hand-derived from the C# lines cited in each test; the context-rules reuse the 9c3b fixtures'
  item classes (`fixture_02`, `04`, `05`, `08`, `10`, `11`, `18`, `20`, `24`, `28`) on the page's arrays and slots.
  The English texts are from the JSON files named in the test module doc.

**Build:** `cargo build --release --workspace` (from `rust/`): finished, no error; no new warning in `trs_input`.

**Not run**
- No vanilla dump of these texts: the T3 page dump (`write_pages_dump`, 9c4a) carries the state rows and the point rows
  (`dump_page`), not the `OnSpecialInteracts` strings, so the dump format is NOT extended here (it carries no texts). A text
  dump needs a `[ui-pages-text]` line from `UiLinkProbe.cs` (`OnSpecialInteracts` per point and page, after each state row)
  and a Rust writer; both are owed at 9f1 with the 9c3b fixtures. Nothing was written for them.
- No probe, oracle, sweep or play test (compile-only rule).

**Gaps and open questions**
1. The view is a snapshot. The actions are recorded and applied by the caller after the call. The view applies only the swap
   (`SwapEquipSlot`), the hide flips and the super cart flip, the values the same call reads. A read after the swap in the same
   call sees the view's exchange, which matches vanilla for the slot and the mouse item; `SwapEquip(ref Main.mouseItem)` and
   `QuickTransfer` (`SlotHost`) are recorded but not modelled, so a read after them is stale (none on pages 0-3 reads it).
2. `SlotHost::item_can_stack` compares the item types only (vanilla `Item.CanStack` is the item port's, 9e/9f). It matters
   only for the quick-transfer path, which the page texts reach only for the mouse's own items.
3. `alternate_click_action` (`GetAlternateClickAction`, outside cs 3983-4505) is the caller's value in the view, not ported.
4. The per-call `&dyn InstructionLookup` of the brief is a `Box` on the host (design note above).
5. Point keys equal the IDs on pages 0-3, so `p.id` stands in for `UILinkPointNavigator.CurrentPoint`. A later page whose key
   differs from its ID must read the navigator's current point through the host.
6. The caller must keep `text.items.mouse` and `text.input_env.mouse_item` equal (9c3a gap 2, 9c3b gap 4).

**Vanilla differences:** none intended.

**Handoff to 9c4b (pages 7, 8, 16-21)**
- Use the pattern above: a `attach_<page>_texts` for each page builder, the page line through `inventory_line`-style
  `command(h, key, names)`, and point functions of `&mut LinkHost`.
- Any slot-item text needs `text.items` filled by the caller each tick (the view), and the lookup set once.
- The text dump (gap in "Not run") is the one check still owed for these texts.

## 9c4b status (2026-12-17)

Code commit 6d5e896 (explicit paths). This status: a second commit. Scope as the split row 9c4b, with the page numbers of
the C# `Load` blocks (the row's ranges name the pages; the page ids come from the `RegisterPage` calls): page 7 equipment
(cp9, cs 990-1077), page 8 tabs (cp10, cs 1078-1157), page 16 PVP (cp16, cs 1561-1679), page 17 info accessories (cp17, cs
1680-1733), page 18 builder accessories (cp18, cs 1734-1780), page 19 buffs (cp21, cs 1965-2003), page 20 display doll
(`uILinkPage2`, cs 746-792), page 21 hat rack (`uILinkPage3`, cs 794-834). No vanilla change, no snapshot, no input bit,
no CALL op, no command kind, no dependency. `pristine/` not edited. FNA not read (not needed). The C# probe is written,
not built or run.

**Files**
- `rust/crates/trs_input/src/pages_equipment.rs` (new, 1,097 lines, about 470 of them tests): `equipment_page`, `tabs_page`,
  `pvp_page`, `info_accessories_page`, `builder_accessories_page`, `buffs_page`, `display_doll_page`, `hat_rack_page` (the
  builders), their `*_update` and `*_enter` handlers, `register_equipment_pages(nav, host)` (vanilla's order: 20 and 21 with
  `automatedDefault: false`, then 7, 8, 16, 17, 18, 19), and the tests.
- `rust/crates/trs_input/src/pages_equipment_text.rs` (new, 349 lines with 9 tests): `buff_text`, `mouse_point_text`,
  `equip_point_text` (180-184), `dye_point_text` (185-189), `doll_point_text` (5100-5118), `hat_rack_point_text` (5000-5003),
  the `attach_*_texts` of the eight pages (the page line on every page, the point texts as the C# `+=` names them).
- `rust/crates/trs_input/src/pages_inventory.rs` (9c4a file, edited): `SCRIPT_PAGE_IDS` (the twelve ids, dump order);
  `PageEnv::change_point` now records the request in `host.out.point_requests`, and `PageEnv::settle` applies a request for a
  point of the same page (`page.current_point = id`, the navigator's `ChangePoint` on the running page) and leaves the others
  in the host. `reset_base` sets `override_point` -1 and `old_page` 1000 (the C# start values), the four buff and NPC icon
  shortcuts (`npcs_icons_per_column` 100). `STATE_KEYS` and `apply_state` gain `buffs_drawn`, `buffs_per_column`, `npcs_total`,
  `npcs_per_column`. `run_page_script` runs the twelve pages and updates a page only when it is valid (see gap 4).
- `rust/crates/trs_input/src/links_initializer.rs` (9c2 file, edited): `LinkFacts.old_page` (`UILinkPointNavigator.OldPage`,
  cs 89, read by the page 8 `EnterEvent`; the caller sets it, the start value is 1000). `SlotArray` gains `DisplayDollEquip`,
  `DisplayDollMisc`, `DisplayDollDyes`, `HatRackItems`, `HatRackDyes` (the tile entity arrays of `TEDisplayDoll` and
  `TEHatRack`, which are not the player's arrays). `LinkHostOut.point_requests` (the `ChangePoint` requests, in order).
- `rust/crates/trs_input/src/lib.rs`: the two module lines and a doc paragraph.
- `csharp/spike/headless/ui_link_pages_script.tsv` (edited): the header names the twelve pages and the new keys; ten state
  rows added (tabs with NPC icons and buffs, the side and extra slots, the buffs in columns, the doll and rack rows, the
  info and PVP rows).
- `csharp/spike/headless/UiLinkProbe.cs` (edited, not compiled): `PageIds` is the twelve ids; each row updates a page only
  when `IsValid()`; `ResetBase` sets `BUFFS_DRAWN` 0, `BUFFS_PER_COLUMN` 0, `NPCS_IconsTotal` 0, `NPCS_IconsPerColumn` 100,
  `OverridePoint` -1 and `OldPage` 1000; `ApplyState` handles the four new keys; `ReadBack` prints them.

**The design (for 9c4c and the later pages)**
- The builders are the 9c4a pattern: `UILinkPage::new()`, the points with `point(id, left, right, up, down)` (the C# argument
  order), the `on_update`, `on_is_valid`, `on_enter` handlers, `page_on_left/right`, `default_point` where C# sets it, and
  `attach_*_texts` last.
- A handler reads the facts and the shortcuts into locals first (`let (...) = { let h = link_host(env); ... }`), then calls
  `env.change_point` (the one call that needs `env` again), then writes the page. `EnterEvent` computes the target
  (`move_to_*_if_highlighted`, an `Option`) before the `change_point`.
- `PageEnv` is the test and replay environment; the caller's environment forwards `change_point` to the navigator.

**Caller inputs and outputs**
- Inputs: `LinkFacts`: `equip_page`, `settings_button_pushed_to_side`, `extra_accessory_slots`, `should_pvp_draw`,
  `should_team_select_draw`, `has_space_for_controller_achievement_advisor`, `tile_entity` (doll and rack), `mouse_item_type`
  (the `IsAir` of `Main.mouseItem`), `old_page`, `override_point`, `highlighted`, `slot_points` (for the enter handlers),
  `player_inventory`, `in_reforge_menu` and the rest of 9c4a. `Shortcuts`: `INFOACCCOUNT`, `BUILDERACCCOUNT`, `BUFFS_DRAWN`,
  `BUFFS_PER_COLUMN`, `NPCS_IconsTotal`, `NPCS_IconsPerColumn`. The texts: `text.lookup`, `text.kc`, `text.triggers`,
  `text.items` (the `SlotView`: the player's `miscEquips` and `miscDyes`, and for the tile entity the five `DisplayDoll*` and
  `HatRack*` arrays, each `SlotArray` keyed by the slot).
- Outputs: the `LinkMap`s, the neighbours, `PageOnLeft/Right` (page 8 from the corner wrap), `DefaultPoint`, `IsValid`, and
  `host.out.point_requests` (the `ChangePoint` calls not on the page).
- Client-kept structs: none (the pages hold only the `LinkMap`s and the navigator's registry).

**Tests (`timeout 100 cargo test --release --lib -p trs_input`: 535 passed, 0 failed, 4 ignored; 44 new: 35 in
`pages_equipment::tests`, 9 in `pages_equipment_text::tests`)**
- Layout: `point_counts_defaults_and_page_links_at_load` (8 pages: 10, 4, 9, 12, 12, 51, 19, 4 points; defaults 180, 305,
  1550, 1558, 6000, 9000, 5100, 5000; sides; `point_page`), `initial_neighbours_equal_the_hand_derivation` (49 rows, each
  cited by its C# block in the test, the 5104 and 5105 rounding (44 and 45, Math.Round ties-to-even) included).
- Rewrites with a fixture per row (the hand values are cited in the test bodies): page 7 (5 states: base, buffs 3, buffs 1,
  the reset, the other points), page 8 (base, settings side with two extra slots, one extra slot, the NPC rows with 25, 8 and
  0-per-column icons (the quirk 5 icons -> 604), the buffs rows, the corner wraps for creative menu, new crafting, pip, doll and
  rack), page 16 (base, team without info, team with two info, advisor with the side and two extra slots, advisor with one info,
  team and advisor without info), page 17 (one, three with team, two with advisor and side, zero (the `ChangePoint(1557)` request),
  the cursor past the last accessory), page 18 (three, twelve, the cursor past the count, validity), page 19 (no buffs,
  three in columns of two, ten per column, fifty in columns of ten, validity), page 20 validity, page 21 has no validity event.
- Enter: `tabs_enter_moves_to_the_highlighted_armour_slot` (request 105), `tabs_enter_does_nothing_...` (no mouse item; OldPage 3),
  `display_doll_enter_moves_to_the_highlighted_slot` (the same-page request sets `current_point` 5118).
- Script: `the_script_dumps_all_twelve_pages_in_id_order`; the existing `page_script_parses_and_runs` still passes.
- Texts (English JSON, the keys `LegacyMisc` 53 "Select", 56 "Close", 64 "Switch menu", 77 "Show visuals", 78 "Hide visuals",
  94 "Try Removing" (Legacy JSON line 941) and `UI.EnableSuperCart` "Enable Minecart Boost" (en-US JSON line 305)): the page line
  of the eight pages (state 1), the tab, PVP, info and buff points (states 2-5), the misc equip points 180-182 (state 6: "[Grapple]:
  Hide visuals   " on 180 and 181, the super cart line on 182), the display doll and hat rack empties (states 7-8), the builder
  points (state 9).
- Not checked by the test: the expected strings are hand-derived from the C# lines cited, not from a vanilla dump.

**Build:** `cargo build --release --workspace` (from `rust/`): finished, exit 0; no new warning in the touched files.

**Not run**
- The probe: `UiLinkProbe.cs` (`RunPages` for the twelve pages) is not compiled and not run; `tools/build-ui-link-probe.sh` not run.
- The Rust dump: `write_pages_dump` (ignored) covers the twelve pages through `run_page_script`; not run (the brief: no probes).
- No text dump (see gap 1); no oracle, sweep or play test.

**Gaps and open questions**
1. **The text dump is not written.** The brief allowed it "if cheap"; it is not: the Rust side needs the English `InstructionLookup`
   of the test module (which panics on unknown keys) and the gamepad UI bindings (`ProfileGamepadUI`) as vanilla's defaults,
   and both sides need the empty and filled slot fixtures. The 9c4a2 gap is still open; the page texts of 7-21 are owed to the
   same dump (9f1 or 9f2).
2. **Empty-slot texts of the doll and the rack are hand-derived.** The tests say "" for the doll slots 0, 8 and 18 and the rack
   slots 0 and 2 with an empty slot and mouse (contexts 23, 24, 39, 38, 26, 27, 25). The C# rule of the empty slot (cs 4389)
   was checked only for context 0. The Rust outputs match, but this is not confirmed against vanilla.
3. **The tile entity arrays are the caller's.** `SlotArray::DisplayDoll*` and `HatRack*` are filled by the caller's `SlotView`
   each tick (the `_equip`, `_misc`, `_dyes` of the open tile entity). They are not the player's arrays, so the identity tests of
   ItemSlot (cs 869, 875, 3014, 3025, 4260, 4264) are false for them, as for vanilla's tile entity arrays. The caller's wiring
   (step 10b, the tile entities) must do this.
4. **T3 validity gate (changes the 9c4a script semantics).** `run_page_script` and `UiLinkProbe.RunPages` update a page only
   when it is valid. The navigator updates only its current page, which is valid, so this is the vanilla rule. The 9c4a
   row `no_inventory` (`player_inventory=0`) now leaves pages 0, 1 and 3 un-updated; their earlier rows are unchanged. Nothing
   was run, so no recorded result changes. Say so if the user wants the 9c4a rows back as they were.
5. **`ChangePoint` across pages is not modelled.** `PageEnv::settle` applies a request only for a point of the same page.
   The info page's `ChangePoint(1557)` with no accessory (cs 1708-1709) names a point of page 16, so the caller's navigator
   changes the page (with `Enter`, `Leave` and the defaults). The unit test checks the request only. The probe cannot reach it
   (the gate skips invalid pages, and page 17 is invalid with no accessory), so the probe rows do not cover it either.
6. **The `OnSpecialInteracts` of the point 5118 is the doll's text (cs 786), and of 9050 the buff text;** the loops of cs 1968-1972
   and 762-783 are covered by the point counts; the texts of 5118 are in the doll test (state 7).
7. **Page 8's `EnterEvent` needs `old_page`.** The caller sets `LinkFacts.old_page` from the navigator's `OldPage` before a
   page change. The start value is 1000 (`reset_base`).

**Vanilla differences:** none intended. The doll row's `Math.Round` (ties to even, cs 764-769) and the 5-icon quirk (cs 1131-1135:
100 means the total) are kept.

**Handoff to 9c4c (the producer sites)**
- The eight pages are built, registered in `register_equipment_pages`, and their texts attached; `pages_inventory` owns the
  registration of pages 0-3 and `SCRIPT_PAGE_IDS` (the twelve ids; add pages 4-6, 9-15, 22-24 with 9c5-9c6 there).
- 9c4c: the `SetPosition` producers in the 8c/8d draws (`Main.cs` 41, `ItemSlot.cs` 9) feed `LinkPointOut` (the point id and
  position); the page points start at (0, 0) at `Load`, so the producer values are the only positions the pages get.
- The text dump (gap 1) is owed for pages 0-3 and 7-21 together; it needs the English lookup and the default gamepad bindings
  as shared test data (not the test module's `En`).

## 9c4c status (2026-12-17)

Code commit 6171b3c (explicit paths). This status: a second commit. Scope as the split row 9c4c: the `SetPosition` producers
of the ported 8c/8d draws whose ids belong to pages 0-3, 7, 8 and 16-21, plus the `Shortcuts` values those draws write. No vanilla
change, no snapshot, no input bit, no CALL op, no command kind, no dependency. `pristine/` not edited. FNA not read (not needed).
Probes and C# builds not run (none changed; the T3 dump is owed in the final probe pass).

**Result in one paragraph.** Most of the in-scope producers are NOT ported in trs_ui yet (the `DrawInventory` pieces named in
`equip.rs` 18-19 as "not part of this part": loadout buttons, defense counter, page icons, the buffs of EquipPage 2, the
advisor; the PVP icons; the emote and bestiary buttons; the stack-to-chests button). Four producers are ported and now return
their records: info accessories (1558+), builder toggles and the two side icons (6000+), the settings button (308) and the
inventory sort button (302). The ItemSlot producer (`ItemSlot.Draw` 2780) has its position function (`slot_link_point`) but is
not wired into the slot draw (see gap 2). So the page 0-3, 7, 8, 16-21 producers are only partly covered; the table says which.

**Vanilla gate check (the brief's premise).** The brief expected vanilla to guard these producers with `PlayerInput.UsingGamepad`
or `UILinkPointNavigator.Available`, so that the output is empty without a gamepad. Checked by reading each site: none of the
`SetPosition` calls in `DrawInfoAccs` (Main.cs 48301), `DrawBuilderAccToggles` (48663), the two side icons (43456, 43496), the
settings button (`DrawSettingButton` 46553), the loadout buttons (42882), the sort button (42770) or `ItemSlot.Draw` (2780) has
a gamepad guard. They sit inside the draw's own gate (`playerInventory`, `chest == -1 && npcShop == 0`, `!SteamDeck`...) and
`ItemSlot.Draw` checks only `gamepadPointForSlot != -1`. The navigator's `Update` is the one that is gated (`Available`). So
no `gamepad_links` flag was added: the records are produced whenever vanilla's draw runs, as `SetPosition` writes `Points` with or
without a gamepad. The caller decides whether to apply them. If you want the records empty without a gamepad, that is a
deliberate difference from vanilla (it changes nothing visible, since `GetPosition` is read only by the gamepad paths); tell me.

**The table (every `SetPosition` call of `Main.cs` and `ItemSlot.cs`, 42 sites; `Shortcuts` writes below it)**

| file:line | id (expression) | enclosing C# | Rust holder (trs_ui) | status |
|---|---|---|---|---|
| Main.cs 41399, 41433, 41473, 41512, 41552 | 2500, 2501, 2502, 2503 (x2) | `DrawNPCChatButtons` | `npc_chat_buttons.rs` (ported, no record) | DEFERRED 9c6: page 1003 (NPC chat) |
| Main.cs 42225 | 9000 + num28 (buff icons of EquipPage 2) | `DrawInventory` | none (equip.rs 19: "the buff icons of EquipPage 2" not part) | DEFERRED: draw not ported |
| Main.cs 42308 | 1570 (advisor, `num41 - 10 - 47 - 47 - 14 - 14`) | `DrawInventory` | `achievement_advisor.rs` draws it; the position block (num41, num42) is the inventory caller's | DEFERRED: needs the DrawInventory position values in the caller; page 16 |
| Main.cs 42538 | 304 (reforge) | `DrawInventory` | `reforge_panel.rs` (9e2) | DEFERRED 9c5: page 5 (reforge) |
| Main.cs 42733 | 301 (stack to chests, 498, 244) | `DrawInventory` | none (no ChestStack draw in trs_ui) | DEFERRED: draw not ported; page 0 |
| Main.cs 42770 | 302 (sort, 534, 244) | `DrawInventory` | `inworld.rs` `inventory_sort_button` | **DONE**: `InventorySortOut::link_point` (302, 556.5, 266.5) |
| Main.cs 42882 | 312 + i (loadout buttons) | `DrawLoadoutButtons` | none (equip.rs 18: not part) | DEFERRED: draw not ported; page 3 |
| Main.cs 42967 | 600 + num (NPC house icons) | `DrawNPCHousesInUI` | `house_banners.rs` (ported, no record) | DEFERRED 9c5: points 600+i are page 6 (cp8, UILinksInitializer 965) |
| Main.cs 43076 | 1557 (defense counter) | `DrawDefenseCounter` | none | DEFERRED: draw not ported; page 16 |
| Main.cs 43318 | 309 (emote bubbles button) | `DrawEmoteBubblesButton` | none | DEFERRED: draw not ported; page 0 |
| Main.cs 43374 | 310 (bestiary icon) | `DrawBestiaryIcon` | none | DEFERRED: draw not ported; page 0 |
| Main.cs 43456 | 6000 + gamepadPointOffset (block replacer, offset 0 from 48670) | `DrawBlockReplacementIcon` | `inworld.rs` `side_icon` | **DONE**: `BuilderOut::link_points` (6000) |
| Main.cs 43496 | 6000 + gamepadPointOffset (torch swapper, offset 1 from 48677) | `DrawTorchBiomeSwapIcon` | `inworld.rs` `side_icon` | **DONE**: `BuilderOut::link_points` (6001) |
| Main.cs 43609 | 1550 (PVP team icon) | `DrawPVPIcons` | none | DEFERRED: draw not ported; page 16 |
| Main.cs 43685 | 1550 + i + 1 (PVP icons) | `DrawPVPIcons` | none | DEFERRED: draw not ported; page 16 |
| Main.cs 43704, 43716, 43728 | 305, 306, 307 (page icons) | `DrawPageIcons` | none (equip.rs 19: not part) | DEFERRED: draw not ported; page 8 |
| Main.cs 44803, 44860 | 2603, 2604 (hair) | `DrawHairWindow` | `hair_window.rs` (no record) | DEFERRED 9c5: pages 11, 12 |
| Main.cs 44933, 44956, 44985 | 2600, 2601, 2602 (hair) | `DrawHairWindow` | `hair_window.rs` | DEFERRED 9c5 |
| Main.cs 45025 | 2605 + m (hair styles) | `DrawHairWindow` | `hair_window.rs` | DEFERRED 9c5 |
| Main.cs 45202, 45260 | 2803, 2804 (clothes) | `DrawClothesWindow` | none | DEFERRED 9c5: pages 14, 15 |
| Main.cs 45369, 45398, 45429 | 2800, 2801, 2802 (clothes) | `DrawClothesWindow` | none | DEFERRED 9c5 |
| Main.cs 45510, 45552, 45560 | 2806 + m, 2805, 2813 (clothes) | `DrawClothesWindow` | none | DEFERRED 9c5 |
| Main.cs 45638 | 2812 (clothes) | `DrawClothesWindow` | none | DEFERRED 9c5 |
| Main.cs 46553 | 308 (settings button) | `DrawSettingButton` (in-game caller) | `inworld.rs` `settings_button` | **DONE**: `SettingsOut::link_point` (308, drawn position) |
| Main.cs 48301 | 1558 + num3 - 1 (info icons) | `DrawInfoAccs` | `inworld.rs` `info_accessories` | **DONE**: `InfoOut::link_points` (replaces the tuple) |
| Main.cs 48663 | 6000 + num + blockReplaceIcons + torchGodIcons | `DrawBuilderAccToggles` | `inworld.rs` `builder_toggles` | **DONE**: `BuilderOut::link_points` (replaces the tuple) |
| Main.cs 52941 | 2000 + menu rows | `DrawMenu` | menu (`menu*.rs`) | DEFERRED 9c6: page 1000 |
| ItemSlot.cs 2780 | gamepadPointForSlot (contexts 0-57, 100-129, 180-189, 300-314 at most of the slot draws, 5000-5118) | `ItemSlot.Draw` | `slot.rs` `draw_inventory_slot` (no point input) | PARTIAL: function `slot_link_point` DONE and tested; the call site is DEFERRED (gap 2) |

The Main.cs count above is 41 sites (5 NPC chat, 17 inventory, 6 hair, 9 clothes, 4 others); with ItemSlot.cs 2780 it is 42.
Six of the 42 sites are DONE (302, 308, the info icons, the builder toggles and the two side icons: Main.cs 42770, 46553,
48301, 48663, 43456, 43496); the ItemSlot function is written, its call site is not.

**Shortcuts writes in the in-scope draws**
- `INFOACCCOUNT` (Main.cs 48309): DONE, `InfoOut::icon_count` (existing field; the caller writes `Shortcuts.INFOACCCOUNT` from it).
- `BUILDERACCCOUNT` (48684): DONE, `BuilderOut::icon_count` (existing).
- `BUFFS_DRAWN`, `BUFFS_PER_COLUMN` (42233-42234): DEFERRED with 9000 (the EquipPage 2 buff draw is not ported).
- `NPCS_IconsPerColumn`, `NPCS_IconsTotal`, `NPCS_SelectedNPC` (42917-42994, 48408): DEFERRED 9c5 (house icons, page 6). Page 8 reads
  them; until 9c5 the caller must set them (as the 9c4b fixtures do).
- `NPCS_HoveredBanner` (41604, 41701): DEFERRED 9c5 (house banners).
- `NPCCHAT_*` (41400-41513), `OPTIONS_BUTTON_SPECIALFEATURE` (50351-52739), `BackButtonInUse/Lock` (49549, 52164-52166),
  `FANCYUI_SPECIAL_INSTRUCTIONS` (49280): DEFERRED 9c6 (menus, NPC chat, options).

**Files**
- `rust/crates/trs_ui/src/link_points.rs` (new, about 100 lines with 3 tests): `LinkPointOut { id, position }` (position = the C#
  argument, before `* Main.UIScale`), `LinkPointOut::stored(ui_scale)` (cs 479), `slot_link_point(point, position, background_size,
  inventory_scale)` (ItemSlot.cs 2778-2781, `vector = size * inventoryScale`, `* 0.75`; -1 gives None).
- `rust/crates/trs_ui/src/inworld.rs` (edited): `InfoOut::link_points` and `BuilderOut::link_points` are `Vec<LinkPointOut>` (were
  `Vec<(i32, [f32; 2])>`); `SettingsOut::link_point: Option<LinkPointOut>` (308, set where `drawn` is set); `InventorySortOut::
  link_point: Option<LinkPointOut>` (302, set after the gate; `InventorySortOut` no longer derives `Eq`, the f32 field forbids it);
  one new test `sort_producer_stores_the_hand_values_at_three_ui_scales`, and assertions added to the existing sort tests.
- `rust/crates/trs_ui/src/lib.rs`: `pub mod link_points;`.

**Caller inputs and outputs**
- Inputs: none new. The draws take the same inputs as before; the point ids are the draws' own (the slot draw will need the
  point id as an input, gap 2).
- Outputs: the records above, in call order. Conversion for the caller (trs_client, when the layer driver exists in 10a): for each
  `LinkPointOut p` call `UiLinkNavigator::set_position(&mut nav_out, p.id, p.position, ui_scale)` (trs_input `link_navigator.rs`,
  cs 477-480: it records `position * UIScale`); then `apply_positions` writes them when vanilla writes them. trs_ui does not depend on
  trs_input, so the conversion is the caller's (no caller code written in 9c4c: trs_client has no UI driver yet).
- Client-kept structs: none.

**Tests (`timeout 100 cargo test --release --lib -p <crate>`)**
- `trs_ui`: 1184 passed, 0 failed (the full crate; 4 new: `link_points::tests::slot_point_is_the_hand_value_at_three_ui_scales`,
  `slot_point_uses_the_given_background_and_position`, `no_point_records_nothing`, `inworld::inventory_sort_tests::sort_producer_
  stores_the_hand_values_at_three_ui_scales`). The existing sort tests now assert the 302 record when drawn and `None` when the gate
  fails. No test asserts an empty field for the other producers: vanilla records them unconditionally (see the gate check).
- Hand values (cites in the tests): slot (ItemSlot.cs 2483, 2780): background 56 x 56 at 0.85, slot (20, 20): (55.7, 55.7), at UIScale
  1.0, 1.5, 2.0 stored as 55.7, 83.55, 111.4. Sort (Main.cs 42767-42770): (534, 244) + 30 * 0.75 = (556.5, 266.5), stored as
  (556.5, 266.5), (834.75, 399.75), (1113.0, 533.0) at 1.0, 1.5, 2.0.
- `trs_input`: 535 passed, 0 failed, 4 ignored (unchanged; not touched). `trs_client`: 156 passed, 0 failed (unchanged; uses
  `InventorySortOut { drawn, ..Default::default() }`, which still compiles).
- `cargo build --release --workspace` (from `rust/`): finished, exit 0.

**Not run**
- The T3 dump (the producers' positions against vanilla's `SetPosition` lines at three UI scales): owed in the final probe pass; the
  probe has no hook for these records yet (`UiLinkProbe.cs` covers the navigator's pages only).
- No C# build (no C# changed), no oracle, no sweep, no play test.
- No unit tests for the info icon, builder toggle and side icon records: their fixtures (`InfoUi`, `BuilderUi`, `BuilderGates`) need
  the texture and text inputs; the arithmetic is the same as the code (`vector2 + iw*0.75`, `vector + rect*0.15`, `pos + fw*0.65`) and
  the cites are in the code comments. This is owed (add them with the 9c5 fixtures or in a small fixture pass).

**Gaps and open questions**
1. **Most in-scope producers are not drawn yet.** Pages 0 (301, 309, 310, 1570 via the advisor), 3 (312-314), 8 (305-307), 16 (1550,
   1557, 1570), 19 (9000+) need their `DrawInventory` / `DrawPageIcons` / `DrawLoadoutButtons` / `DrawPVPIcons` /
   `DrawDefenseCounter` / `DrawEmoteBubblesButton` / `DrawBestiaryIcon` / buff-icon parts ported before the producer dump can
   pass for those pages. `equip.rs` 18-19 already names the loadout, defense counter, page icons, EquipPage 2 buffs and advisor as
   unported. Decision needed: port them now (a small 9c4c2 with the DrawInventory position values), or let them ride with the
   inventory caller in 10a. Recommend the first: they are the page 0-3 producers the split row asked for.
2. **`ItemSlot.Draw` producer is not wired.** `slot_link_point` exists; `draw_inventory_slot` takes no point id. Wiring needs
   `GetGamepadPointForSlot` (trs_input `item_slot_gamepad.rs`, 9c3b) as an input of the slot draw (a new `SlotDraw` field, or an
   argument), and the 42 `SlotDraw {` literals in the crates would need the field. Not done in 9c4c to avoid touching every caller
   without the user's go; say the word and it is a mechanical change. Note the hotbar contexts (13, 36) are not in the slot ids of
   pages 0-3 anyway.
3. **The gate premise (see "Vanilla gate check").** No `gamepad_links` flag; records are unconditional. Decision wanted only if you
   want a deliberate difference.
4. **The producers reset nothing.** Vanilla's `Points[ID].Position` persists between frames; the records are per call. The caller
   must apply the records each frame (as the draws run each frame). Fine for the draws; the 9c1b gap 5 applies.
5. **`stored` multiplies by `UIScale`, `LinkPointOut` holds the pre-scale position.** The three-scale tests check `stored`, which is
   the navigator's rule (cs 479), not a draw arithmetic (the draws do not depend on `UIScale` except through `inventoryScale`).

**Vanilla differences:** none intended. The change of the tuple to `LinkPointOut` is a Rust API change only; the drawn output is
unchanged (the existing tests pass).

**Handoff to the next sub-step (9c5: chests, crafting, shops, dialogs; and the decision in gap 1)**
- The 9c5 producers list (the rows above marked DEFERRED 9c5) is what 9c5 takes: chest (`ChestUI.cs` 7 sites, page 4), crafting
  (`CraftingUI.cs` 17, pages 9-10), banner claiming (13), new crafting (3), the reforge sites (304), the NPC house icons (600+,
  NPCS_*, page 6), the hair (2600-2605, pages 11-12) and clothes (2800-2813, pages 14-15) windows.
- Before 9c5, decide gap 1 (port the DrawInventory producers now or with 10a) and gap 2 (wire `slot_link_point` with the point id input).

## Coordinator decisions after 9c4c (2026-12-17)
- No gamepad guard on the producers: vanilla has none at these sites, so records are produced whenever the draw runs (matches vanilla; the caller drops them with no gamepad).
- Draws not ported in `trs_ui` (loadout buttons 312+, page icons 305-307, PVP icons 1550, defense counter 1557, advisor 1570, EquipPage 2 buffs 9000+, stack-to-chests 301, emote/bestiary buttons 309/310) are NOT ported in step 9: they are draw ports (step 8 scope gaps) and their link-point producers come with them in step 10a (the inventory caller). Recorded as a handoff item.
- `ItemSlot.Draw` producer wiring (`GetGamepadPointForSlot` into the slot draw) and the missing unit tests for info/builder/side-icon records: done in the follow-up 9c4c2.

## 9c4c2 status (2026-12-17)

Code commit fca0617 (explicit paths). This status: a second commit. Scope: the follow-up to 9c4c named in "Coordinator decisions
after 9c4c": (1) the `ItemSlot.Draw` producer wired into the slot draw, (2) the missing unit tests for the info, builder and
side-icon records, (3) the caller's conversion to the navigator. No vanilla change, no snapshot, no input bit, no CALL op, no
command kind, no dependency. `pristine/` not edited. No C# touched, so `tools/build-*.sh` not run. No probe, oracle or sweep run.

**Files**
- `rust/crates/trs_ui/src/slot.rs`: `SlotDraw` gains `pub link_point_id: i32` (-1 = none, cs 2778 `!= -1`). `draw_slot_inner` now
  returns `Result<Option<LinkPointOut>, SlotDrawError>`; its last line is `slot_link_point(d.link_point_id, d.position,
  [value.size], s)` (cs 2780: `position + vector * 0.75`, `vector = value.Size() * inventoryScale`, cs 2483; no early return in
  the C# between 2083 and 2783, so the record is made on every path that draws). New public `draw_inventory_slot_linked`; the
  existing `draw_inventory_slot_highlighted` and `draw_pip_slot` keep `Result<(), _>` (they map the record away). Tests:
  `link_point_draw_tests` (2).
- `SlotDraw` literals: every one of the 25 existing literals in `trs_ui` (`src/` and `tests/`: `chat_item.rs`, `crafting.rs`,
  `crafting_pips.rs`, `equip.rs`, `inworld.rs`, `radial_hotbars.rs`, `slot.rs`, `tests/inventory_coins.rs`, `tests/slots_hotbar1.rs`)
  gained `link_point_id: -1`. No other crate builds a `SlotDraw`.
- `rust/crates/trs_ui/tests/inworld2.rs` (edited): 5 new tests with synthetic fonts (no glyphs; the positions do not depend on
  the text): `info_icon_records_closed_inventory_at_three_ui_scales`, `info_icon_records_open_inventory_horizontal_at_three_ui_scales`,
  `info_icon_hidden_watch_moves_the_compass_up_one_row`, `builder_records_all_on_at_three_ui_scales`,
  `builder_records_ruler_only_at_three_ui_scales`. The helper `assert_points` checks ids, positions and `stored` at 1.0, 1.5, 2.0.
- `rust/crates/trs_client/src/link_points.rs` (new): `link_points_to_navigator(out: &[trs_ui LinkPointOut], nav: &mut
  UiLinkNavigator, ui_scale)`: `set_position` for each record into a local `NavigatorOut`, then `apply_positions`. 2 tests.
  `rust/crates/trs_client/src/lib.rs`: `pub mod link_points;`.

**The caller's id (how the producer is fed).** trs_ui cannot call trs_input, so the caller computes
`trs_input::item_slot_gamepad::gamepad_point_for_slot(...)` and writes `SlotDraw.link_point_id`. Every existing caller passes -1
(no caller computes the id yet: trs_client has no UI driver, the same as 9c4c). With -1 the draw output is unchanged: the test
`the_point_changes_no_drawn_output` compares the batch calls of -1 and of point 100.

**Hand values (cited in the tests)**
- Slot (ItemSlot.cs 2483, 2780): background 56 x 56, scale 0.85, slot at (20, 20): vector 47.6, times 0.75 = 35.7, point (55.7, 55.7);
  stored 55.7, 83.55, 111.4 at 1.0, 1.5, 2.0.
- Info icons (Main.cs 48383 GetInfoAccIconPosition, 48250, 48264, 48301, 48253): closed inventory, screen 1152 x 864, map style 1
  enabled: X 872, Y 229; watch (loop i 0, id 1558) at (882.5, 365.5); compass (i 1, id 1559) at (882.5, 387.5). Open inventory,
  horizontal: X = 862 + 20 * drawn, Y 355: (872.5, 365.5) and (892.5, 365.5). Hidden watch: the compass takes i 0: (882.5, 365.5),
  id 1558, INFOACCCOUNT 1.
- Builder toggles (Main.cs 48446-48452, 48687 GetBuilderAccsCountToShow, 48663 record): all on: total 12, flag true, start.Y 101,
  ten toggles at (12.1, 79.1 + 24 num), ids 6002 + num; block replacer (43420, y 23, frame 24 x 22) id 6000 at (15.6, 37.3); torch
  swapper (43460, y 47, frame 26 x 24) id 6001 at (16.9, 62.6); BUILDERACCCOUNT 12. Ruler only: total 2, flag false, ruler id 6001
  at (12.1, 79.1); block replacer y 44, id 6000 at (15.6, 58.3); BUILDERACCCOUNT 2.
- The fixture sizes are the test's own (the `assets()` of inworld2.rs: InfoIcon 14 x 14, BlockReplace_0 72 x 22, Extra_211 104 x
  24, BuilderIcons 160 x 32); the real texture sizes are not in this checkout, so the hand values use these sizes.

**Client-kept structs:** none new.

**Tests (`timeout 100 cargo test --release --lib -p <crate>`; integration test by name)**
- `trs_ui` lib: 1186 passed, 0 failed (1184 before, +2 slot tests).
- `trs_ui` `--test inworld2`: 6 passed, 0 failed (the 5 new ones pass on the first run; the existing
  `settings_hints_info_and_builder_equal_vanilla_per_call` passes too, without its font data).
- `trs_client` lib: 158 passed, 0 failed (156 before, +2 link-point tests).
- `cargo build --release --workspace` (from `rust/`): finished, exit 0.

**Not run**
- No probe, no T3 dump of the producers against vanilla's `SetPosition` lines (owed in the final probe pass, as 9c4c).
- No C# build, no oracle, no sweep, no play test.

**Gaps and open questions**
1. **The hotbar slot draw has no producer.** `draw_hotbar_slot` (contexts 13 and 36) still returns `()` and records nothing. Only
   the inventory path (`draw_slot_inner`, used by `draw_inventory_slot_linked`) records. Whether the hotbar contexts have
   gamepad points at all (`GetGamepadPointForSlot` for 13 and 36) is for the caller and 9c3a's table; add the same record there
   if they do.
2. **Callers still pass -1.** Nothing computes `link_point_id` yet. The caller that does (the inventory layer, step 10a) must call
   `gamepad_point_for_slot` for each slot and convert the records with `link_points_to_navigator`.
3. **Unknown ids panic.** `UiLinkNavigator::set_position` asserts the point exists (vanilla's `KeyNotFoundException`). The caller
   must register the pages before it converts the records; the conversion does not guard against a missing page.
4. **Records are unconditional** (9c4c coordinator decision): the conversion applies them whether or not a gamepad is in use.
   Harmless: the navigator reads points only on the gamepad paths. Say so if you want them gated.

**Vanilla differences:** none intended. The record is an out value; the drawn output is the same (the -1 comparison above).

**Handoff**
- The slot producer is wired; the first caller that computes ids is the inventory layer (10a) or the gamepad UI pages (9c5-9c8).
- Next sub-step: the 9c4c split row's successors as planned in the split table (9c5: chests, crafting, shops, dialogs, page 4-6, 9-15, 22-24).

## 9c5 status (2026-12-17)

Code commit 1741a14 (explicit paths: the pages, the shared facts, the reforge producer, the T3 script and probe). This status:
a second commit. Scope: the pages of the split row 9c5 (`UILinksInitializer.cs` 660-744, 836-873, 875-905, 906-989, 1158-1307,
1308-1386, 1387-1469, 1781-1897, 1954-1964, 2004-2066), and the producer sites as far as the draw is ported in `trs_ui` (the
table below). No snapshot, no input bit, no CALL op, no command kind, no dependency. `pristine/` not edited. FNA not read (not
needed). The C# probe `UiLinkProbe.cs` compiles (`tools/build-ui-link-probe.sh`, 0 errors); no probe run.

**Files**
- `rust/crates/trs_input/src/pages_containers.rs` (new, ~1,000 lines with tests): pages 4 `chest_page` (cp6), 13 `npc_shop_page`
  (uILinkPage4), 5 `reforge_page` (cp7), 6 `housing_page` (cp8), 22 `banner_small_page` (uILinkPage9), 23 `banner_big_page` (cp22),
  `register_container_pages` (all 13 pages in vanilla order: 4 with `automatedDefault: false`, the others default), and the shared
  helpers: `point_text`, `plain_text`, `command`, `command_arg` (`GetTextValue(key, arg)`), `right_stick_command` (the literal
  `RightStickAxis` binding, cs 27), `context_text` (the short `GetGamepadInstructions(context)` overload), `ref_item_text`
  (the `ref` overload for `RefItem::Reforge` and `RefItem::Guide`, the item copied in and back), `craft_slot_text`,
  `pip_or_craft_late_text`, `banner_late_text`, `stick_step`.
- `rust/crates/trs_input/src/pages_crafting.rs` (new, ~400 lines with tests in `pages_containers`): pages 9 `craft_small_page`
  (cp11), 10 `craft_big_page` (cp12), 24 `new_crafting_page` (uILinkPage8).
- `rust/crates/trs_input/src/pages_world.rs` (new, ~300 lines): pages 11 `hair_style_page` (cp13), 12 `hair_colour_page`
  (uILinkPage5), 14 `clothes_style_page` (uILinkPage6), 15 `clothes_colour_page` (uILinkPage7).
- `rust/crates/trs_input/src/links_initializer.rs`: `SlotArray` gains `Chest`, `Bank`, `Bank2`, `Bank3`, `Bank4`, `Shop` (the
  chest, bank and shop arrays, the caller fills them). `LinkFacts` gains 16 fields with C# cites (chest_or_shop_ui_visible,
  in_pip_crafting, in_guide_craft_menu, craft_grid_classic, clothes_window, hair_styles_available, reforge_item_type,
  mouse_item_stack, mouse_item_max_stack, banner_focused_item_type, any_available_banners, housing_cursor_active, housing_tile,
  npc_full_names). `MainState` gains pips_use_grid, rec_start, hair_start, sel_clothes, was_dragging_player_audio,
  voice_pitch_offset. `LinkHostOut` gains lock_tile_interactions and hurt_sounds. `UiCall` gains BannerNavigatePipsList,
  BannerNavigatePipsGrid, BannerResetGridSelection, WorldKickOut, PerformHousingCheck, TryMovingNpc.
- `rust/crates/trs_input/src/pages_inventory_text.rs`: `SlotView` gains `reforge` and `guide` (the ref items).
- `rust/crates/trs_input/src/instructions.rs`: `InstructionLookup::text_with_arg(key, arg)` (default: `{0}` replaced in `text`).
- `rust/crates/trs_input/src/pages_inventory.rs`: `SCRIPT_PAGE_IDS` is 25 pages (id order); `STATE_KEYS` gains 22 keys; `apply_state`
  and `reset_base` set them; `run_page_script` registers the container pages.
- `rust/crates/trs_input/src/pages_equipment.rs`: the script test now checks 25 pages.
- `rust/crates/trs_input/src/lib.rs`: three module lines.
- `rust/crates/trs_ui/src/reforge_panel.rs`: `ReforgeOut.link_point: Option<LinkPointOut>` (id 304, `reforge_button_point`), the
  `Eq` derive dropped (f32 field), one test.
- `csharp/spike/headless/UiLinkProbe.cs` and `ui_link_pages_script.tsv`: 25 pages, the 22 new keys (settable ones set; the
  computed ones are read-back only, listed in the TSV header), 21 new rows (chest, shop, reforge, housing, crafting, banners,
  hair, clothes). The `ReadBack` line is not extended.

**Caller inputs and outputs**
- Inputs (per call): `LinkFacts` (the new fields), `MainState` (`num_available_recipes`, `focus_recipe`, `rec_start`, `hair_start`,
  `sel_clothes`, `was_dragging_player_audio`, `voice_pitch_offset`, the colour fields), `Shortcuts` (CRAFT_*, NPCS_*), the
  `SlotView` items (chest, bank, shop arrays by `(SlotArray, slot)`, `reforge`, `guide`, `mouse`, `trash`), the triggers.
- Caller must keep equal: `LinkFacts::rec_start` and `MainState::rec_start` (`TryQuickCrafting` reads the facts copy; the page 10
  handler writes both); `LinkFacts::override_point` (the navigator's OverridePoint).
- Outputs: `LinkHostOut` (sounds 12, `UiCall`s in order, lock "MouseLeft" or "Grapple", revert to mouse mode, `release_inventory_cleared`,
  `lock_tile_interactions`, `hurt_sounds`, slot effects of the texts, commands of `TryQuickCrafting` (kind 11, quick craft)),
  the navigator's point changes (`change_point` through `LinkEnv`), the `MainState` writes (the colours, the bars, the scroll,
  the pip grid).
- Client-kept structs: none new.

**Tests** (`timeout 100 cargo test --release --lib -p trs_input`: 594 passed, 0 failed, 4 ignored; 535 before, +59)
- Initial `LinkMap` per page, with C# cites (a table test each): chest (the 40-slot grid rules, the extra points 500-505 and their
  Add order), shop, reforge, housing, craft small (the 40-recipe grid is the fixture), craft big (the 8000 points), hair style,
  hair colour, clothes style, clothes colour, new crafting (the 1000 points), banner small and big.
- Update and enter fixtures (at least 5 per page with events): chest (4 chest states); reforge (item, empty with and without an
  override, enter); housing (3 columns and 7 icons, 0 means 100, the valid tab); craft small (40 recipes classic, no recipes, guide
  menu, the reach end focus, enter with and without recipes); craft big (40 recipes 5 x 8, a 7-recipe cap, scroll with the caps,
  the quick craft quirk); banner small (the claim states, reach end, enter); banner big (grid moves, enter and leave, the corner
  wrap); hair style (the list end, the list scroll); hair colour (the stick step, no stick, the luminance floor); clothes style
  (enter, leave); clothes colour (the four `selClothes` targets, the voice pitch with the hurt sound on release, enter).
- Text tests: the page lines, the housing text (none, check, evict, assign, the grapple press and its blocked case), the claim
  text (6 states), the reforge "Select", the craft editor's classic toggle, the craft big "Select" (quick craft never shown).
- Registration: the thirteen pages on their ids with their defaults (4 -> 400, 5 -> 303, 13 -> 2700).
- The T3 script test (`pages_equipment::tests::the_script_dumps_all_pages_in_id_order`) runs the 21 new rows and the 25-page
  dump without a panic.
- `trs_ui` (`cargo test --release --lib -p trs_ui`): 1187 passed, 0 failed (1186 before, +1 reforge button test).
- `cargo build --release --workspace` (from `rust/`): exit 0. `tools/build-ui-link-probe.sh`: 0 errors. `bash -n` on the tools
  scripts: no change to them.

**Not run**
- The T3 page dump against vanilla (`UiLinkProbe` with `UI_LINK_PAGES_SCRIPT`): the 25-page script is written, not run. The
  `ReadBack` line does not print the new keys, so the read-back is not checked for them.
- The producer dump (the `SetPosition` records against vanilla's at three UI scales): owed with the producers below.
- The text dump (`OnSpecialInteracts` strings per point and state): owed (9c4a2 gap, same as before).
- No oracle, sweep, or play test.

**Producer sites (every `SetPosition` of the 9c5 scope; DONE or DEFERRED)**

| file:line | id | enclosing | Rust holder | status |
|---|---|---|---|---|
| Main.cs 42538 | 304 (reforge button, centre + size/4) | `DrawInventory` | `reforge_panel.rs` | **DONE**: `ReforgeOut.link_point` (`reforge_button_point`), set when the button is drawn |
| UI/ChestUI.cs 245, 248, 251, 254, 257, 260, 263 | 500, 501, 502, 504 (x2), 503, 505 | `ChestUI` (chest draw) | none (no chest draw in `trs_ui`) | DEFERRED 10a: draw not ported |
| UI/CraftingUI.cs 273, 338 | `gamepadPointId` (craft slot, nearby toggle) | `CraftingUI` | `crafting.rs` draws the slots with `link_point_id: -1` (334, 366, 394) and the toggle | DEFERRED (not done in this pass): the draw is ported, the ids and the toggle record are the next pass (gap 1) |
| UI/BannerClaimingUI.cs 261 | 11002 | `BannerClaimingUI` | none | DEFERRED 10a: draw not ported |
| Main.cs 42967 | 600 + num (house icons, page 6) | `DrawNPCHousesInUI` | `house_banners.rs` (no record) | DEFERRED (not done in this pass): ported draw, next pass (gap 1) |
| Main.cs 44803, 44860 | 2603, 2604 (hair buttons) | `DrawHairWindow` | `hair_window.rs` (no record) | DEFERRED (not done in this pass): ported draw, next pass (gap 1) |
| Main.cs 44933, 44956, 44985 | 2600, 2601, 2602 (hair bars) | `DrawHairWindow` | `hair_window.rs` | DEFERRED (not done in this pass), as above |
| Main.cs 45025 | 2605 + m (hair styles) | `DrawHairWindow` | `hair_window.rs` | DEFERRED (not done in this pass), as above |
| Main.cs 45202-45638 (9 calls) | 2800-2813 (clothes) | `DrawClothesWindow` | none | DEFERRED 10a: draw not ported |
| ItemSlot.cs 2780 (shop, chest, craft slots) | `gamepadPointForSlot` (contexts 3, 4, 15, 22, 32, 35) | `ItemSlot.Draw` | `slot.rs` `draw_inventory_slot_linked` (9c4c2) | DEFERRED 10a: the caller computes the id (`gamepad_point_for_slot`) |
| UI/NewCraftingUI.cs | none | (no `SetPosition` in the file) | | the brief's count (3) does not hold: no producer in this file |

The table says what was done. Not done in this pass: the craft slots and the toggle, the house icons, the hair producers and the
chest, shop and clothes slot ids (the slot path needs the caller's ids). These are the next pass (9c5b) if the user wants them
before 10a. Reason: the pages and texts were the bulk of the sub-step; the producers need the draw geometry of each ported draw
read against its C# (the reforge one was the one with a single call).

**Gaps and open questions**
1. Producers listed as DEFERRED above (the ported draws in `crafting.rs`, `house_banners.rs` and `hair_window.rs` have no records yet).
   Decision wanted: do them as 9c5b before 10a, or leave them to 10a's inventory and window callers.
2. Vanilla quirk kept: `CraftBigPage`'s point text calls `TryQuickCrafting(22000, id)` with the absolute id (cs 1318), so
   `recStart + id >= numAvailableRecipes` and the quick craft is never offered (the "Quick craft" hint and the kind 11 request
   never appear). The port does the same. Tell me if you want it fixed; it is a vanilla bug, not a port difference.
3. The `Vector3.Clamp` and `Main.rgbToHsl` in pages 12 and 15 are unused in vanilla; not ported (no effect).
4. `hsl_to_rgb` is the `links_initializer` function (alpha 255 for the sliders, cs 2400-2475).
5. The text of the page-level late texts of pages 9 and 10 is `GetGamepadInstructions(InPipBanner ? 35 : 22)`: checked by the
   code, not by a text dump (the owed dump).
6. Keys computed by vanilla (`chest_ui`, `in_pip_crafting`, `banners`, `hair_styles`, `rec_start`, `craft_classic`) are set on the
   Rust side only: the C# probe does not set them (the read-back covers them once the `ReadBack` line is extended).
7. The housing text reads the NPC names from `LinkFacts::npc_full_names` (empty when the caller does not fill it).

**Vanilla differences:** none intended. The Rust `SlotArray` and `UiCall` additions are API only; the C# probe keeps the vanilla
values.

**Handoff to the next sub-step (9c5b, or 9c6 if the producers are left to 10a)**
- The pages 4, 5, 6, 9-15, 22-24 are registered by `register_container_pages`; the 25-page script covers them.
- The producer list above is what 9c5b takes (crafting, house icons, hair): each is a record from a ported draw, with its
  hand values cited from the C# (the `SetPosition` argument) and a three-scale test like the reforge one.
- The text dump (the owed `[ui-pages-text]` line) and the T3 run are owed with 9c5b or the final probe pass.

## Coordinator decisions after 9c5 (2026-12-17)
- Vanilla quirk kept: the craft-big point text calls `TryQuickCrafting(22000, id)` with the absolute id (UILinksInitializer.cs 1318), so the quick-craft hint never appears; the port matches vanilla (VALIDATION_RULES: same input, same output).
- Producers for draws that ARE ported in `trs_ui` but not wired (crafting slots/toggle 273/338, house icons 600+, hair 2600-2605) are done in 9c5b; producers for draws not ported stay with 10a.

## 9c5b status (2026-12-17)

Code commit 9e58999 (explicit paths: `crafting.rs`, `crafting_pips.rs`, `hair_window.rs`, `hair_window_buy.rs`, `hair_window_picker.rs`,
`hair_window_grid.rs`). This status: a second commit. Scope: the producers of the split row 9c5b for the draws that are ported in
`trs_ui`. No snapshot, no input bit, no CALL op, no command kind, no dependency, no vanilla change. `pristine/` not edited. No C#
touched (no `tools/build-*.sh`), no FNA read. No probe, oracle, sweep or play test run (none written in this step either).

**Correction to the 9c5 handoff.** The 9c5 table put the house icons (Main.cs 42967, `SetPosition(600 + num)`) on
`house_banners.rs`. That file is the world layer "Town NPC House Banners" (Main.cs 41592-41715), not `DrawNPCHousesInUI`. The
icons' draw is not ported anywhere in `rust/` (no `HeadListOrder`, no `CannotBeDrawnInHousingUI`), so the 600+ site is DEFERRED
to 10a with its draw, not done here.

**Files and what they return**
- `crafting.rs`: `CraftSlotPoints` (the ids the caller gives: `FANCY_UI0`, the current point, the gamepad highlight flag,
  `NEW_CRAFTING_UI_CRAFT_SLOT`, `NEW_CRAFTING_UI_MATERIAL0`), `grid_slot_point`, `CraftingPanelInput::slot_points: Option<_>`
  (`None` gives id -1 and no record), `CraftingPanelOut::link_points: Vec<LinkPointOut>` (the grid cells, then the result, then the
  materials, in the port's draw order). The slots now draw through `draw_inventory_slot_linked` (9c4c2's producer path).
- `crafting_pips.rs`: `PipsOut::link_points`; `GridToggleIn::point_id` and `ChestToggleIn::point_id` (the caller's id). `grid_toggle`
  and `chest_toggle` record `(point_id, (craftX, craftY))` before the hover, unscaled.
- `hair_window.rs`: `HairOut::link_points`, filled by the three parts in vanilla's order (buy and cancel, picker, grid).
- `hair_window_buy.rs`, `hair_window_picker.rs`, `hair_window_grid.rs`: the producers themselves (see the table).

**Producer sites (every `SetPosition` of the 9c5b scope; DONE or DEFERRED)**

| file:line (pristine) | id | enclosing | Rust | status |
|---|---|---|---|---|
| GameContent/UI/NewCraftingUI.cs 75 (`ItemSlot.Draw` context 41, slot 0) | `FANCY_UI0`, or `CurrentPoint` for the hovered cell under the gamepad rule (NewCraftingUI.cs 61-68; ItemSlot.cs 3100-3106) | `ItemGrid.DrawSlot` | `crafting.rs` grid loop (`grid_slot_point`) | DONE |
| GameContent/UI/NewCraftingUI.cs 460 and 569 (context 42) | `NEW_CRAFTING_UI_CRAFT_SLOT` (20000; ItemSlot.cs 3109-3110) | `DrawChildren` via `DrawRecipeSlot` | `crafting.rs` result draw | DONE |
| GameContent/UI/NewCraftingUI.cs 476-477 (context 43) | `NEW_CRAFTING_UI_MATERIAL0 + j` (20001 + j; ItemSlot.cs 3111-3112, `NewCraftingUI_MaterialIndex = j` at 476) | `DrawChildren` | `crafting.rs` material draw | DONE |
| UI/CraftingUI.cs 273 (`SetPosition(gamepadPointId, (craftX, craftY))`) | 11001 (Main.cs 42617, pip list); 20030 (NewCraftingUI.cs 494, new window) | `DrawGridToggle` | `crafting_pips.rs` `grid_toggle` | DONE (producer). The new window's toggle draw is not in `trs_ui` yet, so 20030 is not produced by a caller; the id is the caller's argument |
| UI/CraftingUI.cs 338 (`SetPosition(gamepadPointId, (toggleNearbyX, toggleNearbyY))`) | 11003 (Main.cs 42620); 20031 (NewCraftingUI.cs 498) | `DrawCraftFromNearbyChestsToggle` | `crafting_pips.rs` `chest_toggle` | DONE (producer), same caveat for 20031 |
| Main.cs 44803 | 2603 (price text, `(num19, num20) + MeasureString * 0.5`) | `DrawHairWindow` | `hair_window_buy.rs` `draw_buy_and_cancel` | DONE |
| Main.cs 44860 | 2604 (cancel text, `(num19 + 130, num20) + ...`) | `DrawHairWindow` | `hair_window_buy.rs` | DONE |
| Main.cs 44933 | 2600 (hue, `(num4, num3) + Hue.Size() / 2`) | `DrawHairWindow` | `hair_window_picker.rs` `draw_picker` | DONE |
| Main.cs 44956 | 2601 (saturation bar, row + 26) | `DrawHairWindow` | `hair_window_picker.rs` | DONE |
| Main.cs 44985 | 2602 (luminosity bar, row + 52) | `DrawHairWindow` | `hair_window_picker.rs` | DONE |
| Main.cs 45025 | 2605 + m (style cells, `(num30, num31) + InventoryBack.Size() * 0.75`) | `DrawHairWindow` | `hair_window_grid.rs` `draw_grid` | DONE |
| Main.cs 42967 | 600 + num (house icons) | `DrawNPCHousesInUI` | not ported | DEFERRED 10a (the draw is not ported; see the correction above) |
| GameContent/UI/NewCraftingUI.cs 443 (`DrawRecipeSlot`, context 7, guide slot) | `NEW_CRAFTING_UI_GUIDE_SLOT` or `CRAFTS_SMALL` (ItemSlot.cs 3075-3081) | `DrawChildren` | not ported (no guide slot draw in `crafting.rs`) | DEFERRED 10a |
| UI/CraftingUI.cs 220, 259, 553 (`ItemSlot.Draw` context 22) | `CRAFTS_SMALL + n + 1` / `CRAFTS_BIG + n` (ItemSlot.cs 3046-3065) | `DrawRecipesList`, `DrawRecipesGrid` | `crafting_pips.rs` (`link_point_id: -1` at 391, 427, 531; `draw_pip_slot`) | DEFERRED: the id needs the `Shortcuts.CRAFT_CurrentRecipe*` and `CRAFT_CurrentIngredientsCount` values that these draws write (CraftingUI.cs 163-164, 208, 216, 225-234, 263) and that `trs_ui` does not carry yet |
| UI/ChestUI.cs 245-263, UI/BannerClaimingUI.cs 261, Main.cs 45202-45638 (clothes) | 500-505, 11002, 2800-2813 | | not ported in 9c5 | DEFERRED 10a (as in the 9c5 table) |

**Tests** (`timeout 100 cargo test --release --lib -p trs_ui`: 1195 passed, 0 failed; 1187 before, +8)
- `crafting::tests::the_grid_cell_point_is_the_current_point_only_for_the_hovered_cell_under_the_gamepad`: the id rule (3 cases).
- `crafting::tests::the_slot_points_are_recorded_at_the_hand_positions_at_three_ui_scales`: one grid cell, the result and the
  materials of recipe 0 (the fixture has 1 to 11 materials, num = 1). Hand values: cell origin + 33 (52 px background,
  `GRID_SCALE` = 3465/4095 gives 44 and 0.75 * 44 = 33); result origin + 39 (1.0); materials + 27.3 (0.7). Checked at UI scales
  1.0, 1.5 and 2.0 through `stored`.
- `crafting::tests::the_hovered_cell_records_the_current_point_under_the_gamepad_rule`: the hovered cell records 3001.
- `crafting::tests::no_slot_points_means_no_records`: `None` gives an empty list (the existing hidden-window test has `None`).
- `crafting_pips::tests::the_toggles_record_their_unscaled_positions_at_three_ui_scales`: 11001 at (94, 450), 11003 at (94, 490),
  and the new window's 20030 at (42, 285), 20031 at (82, 285) (NewCraftingUI.cs 491-498). Scales 1.0 to 2.0 by `stored`.
- `hair_window_picker::tests::the_bars_record_their_centres_at_three_ui_scales`: 2600 (467, 493), 2601 (467, 519), 2602 (467, 545)
  from num4 384, rows 486/512/538 and 166 x 14 bars (halves 83 and 7). Scales 1.0, 1.5, 2.0.
- `hair_window_grid::tests::each_style_cell_records_its_point_at_the_hand_position`: 2605 + m at `num5 + (m % 5) * 56`,
  `num6 + (m / 5) * 56` plus 39 (52 px cell * 0.75). Scales 1.0, 1.5, 2.0.
- `hair_window_buy::tests::the_price_and_the_cancel_record_their_text_centres_at_three_ui_scales`: 2603 and 2604 at the text
  centres. The text widths are the fixture font's `MeasureString`, as the C# uses; the test reads them from the font, so the
  x and y are not hand numbers (only the offsets 18, 156 and 130 are).
- Existing tests (1187) stay green; the hidden-window test now sets `slot_points: None`.

`trs_client` (`timeout 100 cargo test --release --lib -p trs_client`): 158 passed. `cargo build --release --workspace`: exit 0.

**Caller inputs and outputs**
- Inputs added: `CraftingPanelInput::slot_points` (the three ids and the highlight flag, from `point::` in trs_input and
  `Shortcuts.ItemSlotShouldHighlightAsSelected`'s rule), `GridToggleIn::point_id`, `ChestToggleIn::point_id`.
- Outputs added: `CraftingPanelOut::link_points`, `PipsOut::link_points`, `HairOut::link_points`. The caller applies them with
  `UiLinkNavigator::set_position(out, id, position, ui_scale)` (9c4c), in order. Nothing in `trs_client` consumes them yet: the
  inventory and the new-window callers are 10a, so trs_client's compile is unchanged apart from `..Default` literals.
- Client-kept structs: none new.

**Not run**
- No probe, oracle or sweep. The producer dump against vanilla (`SetPosition` records at three UI scales) is owed with the
  final probe pass, as before.

**Gaps and open questions**
1. Main.cs 42967 house icons: the draw is not ported. Decision wanted only if the user wants `DrawNPCHousesInUI` before 10a
   (it needs the head list order, `CannotBeDrawnInHousingUI` and the NPC head textures).
2. Context 22 pip slots (CraftingUI.cs 220, 259, 553) and the guide slot (NewCraftingUI.cs 443, context 7) are DEFERRED: the first
   needs the craft `Shortcuts` writes of the pip list; the second needs the guide slot draw.
3. The result and material scales (`crafting.rs` `scale: 1.0` and `0.7 * num`) are the port's values for `Main.inventoryScale`
   inside `DrawRecipeSlot` (NewCraftingUI.cs 567-568 multiply `Main.inventoryScale` by `scale`). The port takes the multiplier as
   the whole scale, which equals vanilla only if `Main.inventoryScale` is 1.0 there. I did not check that value. The producer uses
   the same scale as the draw, so the record matches the drawn geometry; if the draw is wrong, the record is wrong with it. This
   is a draw question for step 8's owner, not a producer change: please check `Main.inventoryScale` at NewCraftingUI.DrawUI
   (Main.cs 42598) before 10a.
4. Draw order inside the new window: the grid cells are recorded before the detail (result and materials); the vanilla order of
   `DrawUI`'s grid against `DrawChildren` was not checked. The ids differ (3000 and 3001 against 20000 and 20001 + j), so only a
   highlight on a point that is also a material id could show the difference; none is known.
5. The new window's toggles (20030, 20031) are not drawn in `trs_ui` (the window draw has no toggle draw), so no record is produced for
   them yet; the functions take the id.

**Vanilla differences:** none intended.

**Handoff to 10a**
- Apply `link_points` of the crafting window, the pip toggles and the hair window in the caller, in the order the draws return
  them, with `set_position` (9c4c).
- Remaining producers, all with their draws: house icons 600+ (`DrawNPCHousesInUI`), the guide slot and the pip-list context 22
  slots (`Shortcuts` craft values), chests 500-505 and 11002 (the chest and banner-claim draws), clothes 2800-2813.

## Handoff items from 9c5b (coordinator, 2026-12-17)
- Check before 10a: NewCraftingUI.cs 567-568 multiply `Main.inventoryScale` by the DrawRecipeSlot scale; the port uses 1.0 for the result and 0.7*num for materials, equal to vanilla only if `Main.inventoryScale` is 1.0 there (possible step 8 draw difference, not a producer change).
- House icons 600+ (`DrawNPCHousesInUI`, Main.cs 42967) are not ported (`house_banners.rs` is the world banner layer): DEFERRED to 10a with the other unported draws.

## 9c6 status (2026-12-17)

Code commit d1dc08c (explicit paths). This status: a second commit. Scope as the split row 9c6: pages 1000 main menu
(`UILinksInitializer.cs` 108-135), 1003 NPC chat (136-198), 1001 and 1002 in-game options (1470-1560), 1004 fancy UI
(1898-1922), 1005 creative menu (1923-1953); the producers of the 9c6 scope as far as the draw is ported in `trs_ui`.
No snapshot, no input bit, no CALL op, no command kind, no dependency. `pristine/` not edited. FNA not read (not needed).
Corrections to the brief's counts: `IngameOptions.cs` has 2 `SetPosition` calls (1442, 1453) and 19 `UILinkPointNavigator`
references (the Shortcuts writes); `NPCChatPanel.cs` has 1 `SetPosition` (134); point 3000 is the `UIWorldLoad` squiggle
(9c7b) and `UIManageControls` (9c8a), not a 9c6 point.

**Files**
- `rust/crates/trs_input/src/pages_menus.rs` (new, ~1,060 lines with tests): `main_menu_page` (1000), `npc_chat_page` (1003),
  `options_left_page` (1001), `options_right_page` (1002), `fancy_ui_page` (1004), `creative_menu_page` (1005),
  `register_menu_pages` (vanilla order 1000, 1003, 1001, 1002, 1004, 1005), the texts and the handlers.
- `rust/crates/trs_input/src/links_initializer.rs`: `LinkFacts` gains `current_page`, `game_menu`, `menu_ui_visible`,
  `in_game_ui_visible`, `ingame_options_window`, `sign_index`, `social_can_invite` (each with its C# read in the doc);
  `MainState` gains `input_text_escape`, `npc_chat_release`, `mouse_left_release`, `ingame_options_category`;
  `LinkHostOut` gains `gamepad_allow_scrolling` and `page_requests` (the `ChangePage` calls).
- `rust/crates/trs_input/src/pages_inventory.rs`: `PageEnv::change_page` records into `page_requests`; `SCRIPT_PAGE_IDS` is 31
  pages (0-24, then 1000-1005); `new_page_host` initialises the trigger keys the handlers read; `reset_base` sets the new
  start values (`talk_npc` and `sign_index` -1, the menu Shortcuts at their defaults); `STATE_KEYS` and `apply_state` gain
  21 keys; `run_page_script` registers the menu pages.
- `rust/crates/trs_input/src/pages_equipment.rs`: the script test counts pages in groups of 31.
- `rust/crates/trs_input/src/lib.rs`: `pub mod pages_menus;`.
- `rust/crates/trs_ui/src/npc_chat_buttons.rs`: `ButtonsOut` gains `link_points` (2500 + index, the hit rectangle's centre,
  NPCChatPanel.cs 134), `npcchat_new` (true, cs 90) and `npcchat_count` (cs 91). One test `each_button_records_its_centre...`.
- `csharp/spike/headless/UiLinkProbe.cs`: `PageIds` has 31 entries; `ApplyState` sets the settable new keys (reflection
  `SetMember` for `talkNPC`, which has a private setter); `menu_ui`, `in_game_ui`, `social_invite`, `bestiary` are read-back only.
- `csharp/spike/headless/ui_link_pages_script.tsv`: header updated; 7 rows at the end (`menu_open`, `menu_escape`,
  `npc_chat_grid`, `npc_chat_old`, `options_left`, `options_right`, `creative_menu`). The rows avoid the read-back keys.

**The pages (C# lines)**
- 1000: 20 points 2000-2019 (plain links), text `MouseLeft` "Select" + `Inventory` (`Lang.misc[82]`). Update 1 sets
  `GamepadAllowScrolling`; update 2 reads the Inventory key or the escape flag, runs `FancyExit` when the command may run,
  sets `BackButtonInUse` and runs `HandleOptionsSpecials`. Valid and can-enter: `gameMenu && !MenuUI.IsVisible`.
- 1003: 12 points 2500-2511; update: the grid of four columns over `NPCCHAT_ButtonsCount` when `NPCCHAT_ButtonsNew`, else the
  old links 2501-2503 from `NPCCHAT_ButtonsRight` and `Right2`; text `MouseLeft` + `Inventory` "Close"; valid and can-enter:
  (talk or sign) and `NothingMoreImportantThanNPCChat`; enter sets `releaseInventory = false`; leave sets
  `npcChatRelease = false` and locks the tile interactions.
- 1001: 30 points 2900-2929 with the `MouseLeft` text; travel sets `IngameOptions.category` on the page (`CurrentPage`
  check, value below 5); update: the column loop over `INGAMEOPTIONS_BUTTONS_LEFT` (0 means 5), the move to 2900 past the
  column, the category click (`ChangePage(1002)`, categories below 4) and the fancy slot (`ChangePage(1004)` at 4, or 5 with
  social invites); enter sets `CurrentPoint = 2900 + category`; page swaps to 1002 both ways; valid and can-enter:
  `ingameOptionsWindow && !InGameUI.IsVisible`.
- 1002: 30 points 2930-2959; update: the row loop over `INGAMEOPTIONS_BUTTONS_RIGHT`, the move to 2930, the first row's Up
  and the last row's Down, `HandleOptionsSpecials`; enter clears `mouseLeftRelease`; valid and can-enter:
  `ingameOptionsWindow`.
- 1004: 2000 points 3000-4999; update 1 `GamepadAllowScrolling`; update 2 `FancyExit` on Inventory; text: on the bestiary
  Inventory, `UI.SwitchPage` with the hotbar keys, `MouseLeft` and the special instructions; otherwise `MouseLeft`,
  Inventory and the special instructions; enter `CurrentPoint = 3002`; valid and can-enter: `MenuUI.IsVisible ||
  InGameUI.IsVisible`; page move: `OnFancyUIPageMoveAttempt`.
- 1005: 1001 points 10000-11000 and 15000; the same updates, text (Inventory "Close", hotbar keys, `MouseLeft`, the special
  instructions), enter `CurrentPoint = 10000`, valid and can-enter `CanEnterCreativeMenu`, page move, `PageOnLeft 8`,
  `PageOnRight 0`.

**Tests**
- `timeout 100 cargo test --release --lib -p trs_input`: 642 passed, 0 failed, 4 ignored (594 before 9c6; the new ones are in
  `pages_menus::tests`). Table tests per page (counts, defaults, neighbours, swaps, the gates). Update and enter fixtures: 1000
  (scroll, escape, the back command, no gamepad, no press, options specials), 1003 (grid of 3 and 5, old links with none, right,
  right2 and both, enter and leave), 1001 (column move, override, the wrap, the category click, the fourth row, social,
  no gamepad, travel on and off the page, enter), 1002 (rows, move past the rows, enter), 1004 (exit, no gamepad, back
  command 7, enter, page move both states, the text on and off the bestiary, the special keys), 1005 (enter and gate, closed
  states, exit, page move, swaps 8 and 0). Text tests: 1000, 1003, 1001 and 1002 lines, 1004 (both branches and the special
  keys), 1005. The English strings are the test's own stub (`En` in the test module); only the `LegacyMisc.53/56/64` values
  agree with the other test modules; the rest (82, `UI.SwitchPage`, `LegacyMenu.235-238`) are placeholders until the text
  dump runs.
- `timeout 100 cargo test --release --lib -p trs_ui`: 1196 passed, 0 failed (the NPC chat producer test included).
- `cargo build --release --workspace` (from `rust/`): exit 0. `tools/build-ui-link-probe.sh`: `csc exit=0 errors=0`
  (warnings 715, the same as the host build).

**Producer sites (every `SetPosition` of the 9c6 scope)**

| file:line (pristine) | id | enclosing | Rust holder | status |
|---|---|---|---|---|
| NPCChatPanel.cs 134 | 2500 + index | `DrawButtons` | `npc_chat_buttons.rs` `draw_choice_buttons` | **DONE**: `ButtonsOut::link_points` (centre of the hit rectangle) |
| Main.cs 41399, 41433, 41473, 41512, 41552 | 2500-2503 (x2) | Main-side NPC chat buttons (`NPCCHAT_ButtonsLeft/Middle/Right`) | none in trs_ui | DEFERRED 10a: no Main-side button draw is ported (the choice draw above is NPCChatPanel's) |
| Main.cs 52941 and GamepadMainMenuHandler.cs 27 | 2000 (orbit centre) | `DrawMenu` / handler | `main_menu_handler.rs` takes `menu_item_positions`, the menu draws do not fill them | DEFERRED: the menu draws do not produce `MenuItemPositions` yet (plan 70 8g1); 10a |
| IngameOptions.cs 1442 | 2900 + n (tabs) | `Draw` (category column) | `ingame_options*.rs` (no record) | DEFERRED 10a: the tab positions (`vector4`, `vector5`) are not in the cut modules' outputs |
| IngameOptions.cs 1453 | 2930 + num12 (rows) | `Draw` (right side) | `ingame_options*.rs` (no record) | DEFERRED 10a: as above (`vector6`, `vector7`, `skipRightSlot`) |
| GameContent/Creative/CreativeUI.cs 150 | 311 (toggle centre) | `DrawToggleButton` | none (the creative toggle draw is not in trs_ui) | DEFERRED 10a |
| Main.cs 45202-45638 (9 calls) | 2800-2813 | `DrawClothesWindow` | none (no clothes window draw in trs_ui) | DEFERRED 10a (as in 9c5) |
| Main.cs 44803-45025 | 2600-2605 | `DrawHairWindow` | `hair_window*.rs` | DONE in 9c5b (checked: the producers are there; no change in 9c6) |
| UICreativePowersMenu 7 and UICreativeInfiniteItemsDisplay 4 sites (`SetupGamepadPoints`, `MakeLinkPointFromSnapPoint`, `CreateUILinkStripVertical`) | 15000, strip ids | `SetupGamepadPoints` | none | DEFERRED after 9c7a: they build page 1005's links from `UIGamepadHelper` strips (9c7a), which is not built |
| UIWorldLoad.cs 126 (3000) and UIManageControls.cs 965-967 (3000-3006) | 3000+ | world load / controls | none | DEFERRED to 9c7b and 9c8a (their owners); UIVirtualKeyboard 871-889 is out of 1.0 |

**Shortcuts writes**: `NPCCHAT_ButtonsNew` and `NPCCHAT_ButtonsCount` are out values of the choice draw (DONE). Not written
yet: `NPCCHAT_ButtonsLeft/Middle/Right` (Main-side, DEFERRED 10a), `INGAMEOPTIONS_BUTTONS_LEFT/RIGHT` (IngameOptions.cs 197,
DEFERRED 10a), `OPTIONS_BUTTON_SPECIALFEATURE` (IngameOptions.cs 448-1138 and Main.cs 50351, 52244-52739: the gamepad lines
the decision 127 left to step 9; DEFERRED 10a with the draws). The pages read them through the caller's `Shortcuts`, so until
those writes exist the options pages see the start values (5 buttons, feature 0).

**Not run**
- No T3 page dump against vanilla (the probe builds; the run is owed with the final probe pass). The seven new TSV rows are the
  rows the probe will run; `ReadBack` does not print the menu keys.
- No producer dump, no text dump (`[ui-pages-text]`), no oracle, no sweep, no play test (compile-only rule).

**Gaps and open questions**
1. `LinkFacts::talk_npc` still starts at 0 in `LinkFacts::default()` (C# starts at -1). The page script's base row sets -1; any
   caller must set it, or `CanEnterCreativeMenu` (page 0's entry and 1005) reads a talk.
2. The FancyUI and creative texts use `fancy_ui_special_instructions`, which takes the caller's lookup out of the host for the
   call (`LinkHost::text.lookup`); a text call that re-enters the same lookup would panic. None does.
3. `ChangePage` from a handler is recorded in `page_requests` (the test environment) and must be applied by the caller's
   navigator after the handler; the navigator's own `ChangePage` runs `CanEnter` on the target, which the probe does not check.
4. `UILinkPage::swap_page_*` calls `ChangePage(PageOnLeft/Right)` with -1 when the page has no neighbour (1004 has none); the
   record then holds -1. The caller must ignore it, as vanilla's `ChangePage(-1)` would throw; this is a difference to check
   at the navigator level (9c1b behaviour), not new here.
5. The menu's gamepad line 2000 (DrawMenu 52941 and the handler's `menu_item_positions`) waits for the menu draws (8g1) to fill
   `MenuItemPositions`.
6. The options gamepad lines (decision 127) are the largest open part of this sub-step: the Shortcuts writes and the 2900/2930
   producers need the category and row layout of the option cuts (`ingame_options_a..e.rs`) to expose their positions.

**Vanilla differences:** none intended. The Rust `pages_menus` port keeps the C# order of the update events (each `+=` is
one handler) and the settle-after-step rule of 9c1b (a `ChangePoint` from a handler applies when the handler returns).

**Handoff to 9c7a (UIGamepadHelper and character creation)**
- The creative snap points (UICreativePowersMenu, UICreativeInfiniteItemsDisplay) and the screen strips need `UIGamepadHelper`
  (9c7a); the 1005 points 10000-11000 and 15000 are already registered and can take their neighbours from it.
- The options producers and Shortcuts writes (gap 6) and the menu's 2000 are the first items for 10a's inventory and window
  callers, with the draws; list them with the other DEFERRED rows above.
- The text dump and the T3 page run are owed with the final probe pass (the rows are in the script).

## 9c6b status (2026-12-17)

Code commit 4542038 (explicit paths). This status: a second commit. Scope: decision 127's gamepad lines of the options screen
(`IngameOptions.cs`: the 2900 tabs, the 2930 rows and the `Shortcuts` writes) and menu mode 17's focus write, as out values of
the ported draws in `trs_ui`; plus the `LinkFacts::talk_npc` default fix (9c6 gap 1). No snapshot, no input bit, no CALL op,
no command kind, no dependency (`trs_ui` defines the out types; trs_input is not a dependency of trs_ui). `pristine/` not edited.
No C# touched (no `tools/build-*.sh`), no FNA read. No probe, oracle, sweep or play test run.

**Files**
- `trs_ui/src/link_points.rs`: `ShortcutsOut` (`IngameOptionsButtonsLeft(i32)`, `IngameOptionsButtonsRight(i32)`,
  `OptionsButtonSpecialFeature(i32)`), a write to `UILinkPointNavigator.Shortcuts` in the order the draw makes it.
- `trs_ui/src/ingame_options.rs`: `IngameOptionsOut` gains `link_points: Vec<LinkPointOut>` and `shortcuts: Vec<ShortcutsOut>`;
  `Pass` gains `right_count` (`num13`); `special_feature(c, row, value)` = `if (rightHover == num14) SPECIALFEATURE = value`.
- `ingame_options_a.rs` (cut 1): `BUTTONS_LEFT = num9 + 1` (cs 197), the tab points 2900 + n at `vector4 + vector5 * (n + 1)`
  (cs 1437-1443), `BUTTONS_RIGHT = num13` (cs 370); SPECIALFEATURE 2 (music row 1) and 3 (sound row 2).
- `ingame_options_b.rs` (cut 2): SPECIALFEATURE 4 (row 3), 10 (row 6), 11 (row 7), 12 (category 1, row 7).
- `ingame_options_c.rs` (cut 3): SPECIALFEATURE 1 (category 2, row 2), 5, 6, 7 (category 3, rows 1-3).
- `ingame_options_d.rs` (cut 4): SPECIALFEATURE 5, 6, 7, 8 (category 3, rows 6-9, the border bars).
- `ingame_options_e.rs` (cut 5): `link_points_right`: the 2930 + num12 points at `vector6 + zero + vector7 * (num25 + 1)` for the
  rows below `num13` that are not `skipRightSlot` (cs 1446-1455), then `BUTTONS_RIGHT = num12` (cs 1457). The 2900 points are
  emitted in cut 1 (their position does not change after the column; only the list order differs from vanilla).
- `menu_modes_d.rs`: mode 17 (`hair_style`) writes SPECIALFEATURE 9 when `focusMenu == 0` (Main.cs 50350-50352).
- `menu.rs`: `FrameCtx::shortcuts` and `MenuFrame::shortcuts` (empty unless a branch writes one).
- `trs_input/src/links_initializer.rs`: `LinkFacts` loses `derive(Default)`; a manual `Default` sets `talk_npc: -1` and the
  other fields to their type defaults (59 fields, listed in the impl). No test depended on 0 (trs_input: 642 passed, unchanged).

**Producer sites (every `UILinkPointNavigator` line of IngameOptions.cs and the mode 17 line; DONE or DEFERRED)**

| file:line (pristine) | write | enclosing | Rust | status |
|---|---|---|---|---|
| IngameOptions.cs 197 | BUTTONS_LEFT = num9 + 1 | `Draw` (tabs) | `ingame_options_a.rs` draw_a1 | DONE |
| IngameOptions.cs 370 | BUTTONS_RIGHT = num13 | `Draw` (right column setup) | `ingame_options_a.rs` draw_a1 | DONE |
| IngameOptions.cs 448 | SPECIALFEATURE 2 (music, row 1) | category 0 | `ingame_options_a.rs` | DONE |
| IngameOptions.cs 481 | SPECIALFEATURE 3 (sound, row 2) | category 0 | `ingame_options_a.rs` | DONE |
| IngameOptions.cs 514 | SPECIALFEATURE 4 (ambient, row 3) | category 0 | `ingame_options_b.rs` | DONE |
| IngameOptions.cs 559 | SPECIALFEATURE 10 (zoom, row 6) | category 0 | `ingame_options_b.rs` | DONE |
| IngameOptions.cs 609 | SPECIALFEATURE 11 (row 7) | category 0 | `ingame_options_b.rs` | DONE |
| IngameOptions.cs 808 | SPECIALFEATURE 12 (row 7) | category 1 | `ingame_options_b.rs` | DONE |
| IngameOptions.cs 968 | SPECIALFEATURE 1 (background scroll, row 2) | category 2 | `ingame_options_c.rs` | DONE |
| IngameOptions.cs 1138, 1174, 1211 | SPECIALFEATURE 5, 6, 7 (H, S, L bars, rows 1-3) | category 3 | `ingame_options_c.rs` | DONE |
| IngameOptions.cs 1266, 1302, 1338, 1375 | SPECIALFEATURE 5, 6, 7, 8 (border H, S, L, opacity, rows 6-9) | category 3 | `ingame_options_d.rs` | DONE |
| IngameOptions.cs 1442 | SetPosition(2900 + n, vector4 + vector5 * (n + 1)), n in 0..=num9 | `Draw` (tabs) | `ingame_options_a.rs` | DONE |
| IngameOptions.cs 1453 | SetPosition(2930 + num12, vector6 + zero + vector7 * (num25 + 1)) | `Draw` (rows) | `ingame_options_e.rs` `link_points_right` | DONE |
| IngameOptions.cs 1457 | BUTTONS_RIGHT = num12 | `Draw` (end) | `ingame_options_e.rs` | DONE |
| Main.cs 50351 | SPECIALFEATURE 9 (focusMenu 0) | `DrawMenu` mode 17 | `menu_modes_d.rs` hair_style | DONE |
| Main.cs 52244, 52278, 52317, 52356 | SPECIALFEATURE 5, 6, 7, 8 (colour picker H, S, L, A) | `DrawMenu` tail (colour picker, `flag` block) | `menu_tail_a.rs` colour_picker (not wired) | DEFERRED 10a: the tail's MenuItemPositions adds (Main.cs 52261, 52295, 52334, 52373) and the 2000 rule need the frame output (gap 2) |
| Main.cs 52639, 52651, 52663, 52739 | SPECIALFEATURE 2, 3, 4, 1 (the volume and background sliders) | `DrawMenu` tail | `menu_tail_a.rs` volume_sliders / background_slider (not wired) | DEFERRED 10a: as above (MenuItemPositions 52635, 52647, 52659, 52735) |
| Main.cs 52941 | SetPosition(2000, centre + vector6) when MenuItemPositions is empty | `DrawMenu` end | none | DEFERRED 10a (gap 2) |
| Main.cs 50095-50234 (menu mode 2) | none | | | no UILinkPointNavigator line in mode 2 (checked: the only one in that range is 50351, mode 17) |

**Hand values (cited in the tests)** at 1920 x 1080, English, category 0 (`ingame_options_e.rs` `link_tests`): origin (625, 300),
size (670, 480). Tabs: vector4 (792.5, 350), vector5 (0, 47.5): 2900 at (792.5, 397.5), 2907 at (792.5, 730). Right column:
vector6 (1127.5, 350) (no wide override, category 0 nets its -70/+70 pairs to zero), vector7 (0, 420/18), num13 17; the labels
0, 4, 5, 8, 9 are skipped, so 12 rows are recorded (2930-2941); the first (row 1) is at (1127.5, 350 + 2 * 23.333). Stored
values at UI scales 1.0, 1.5 and 2.0 are the positions times the scale (`LinkPointOut::stored`). Final `BUTTONS_RIGHT` = 12.
Not hand-checked: the wide-text override (`vector6.X = origin + 2/3 width`, `zero.X = -40`), categories 1-3 positions.

**Tests** (`timeout 100 cargo test --release --lib -p <crate>`)
- `trs_ui`: 1199 passed, 0 failed (1196 before, +3: `ingame_options_e::link_tests` (2) and `menu_modes_d::shortcut_tests` (1)).
- `trs_input`: 642 passed, 0 failed, 4 ignored (unchanged).
- `trs_client`: 158 passed, 0 failed (unchanged).
- `cargo build --release --workspace` (from `rust/`): finished, exit 0.

**Caller inputs and outputs**
- Inputs: none new (the options and mode 17 read the state they already read).
- Outputs: `IngameOptionsOut::link_points` (apply with `UiLinkNavigator::set_position(out, id, position, ui_scale)`, 9c4c),
  `IngameOptionsOut::shortcuts` and `MenuFrame::shortcuts` (apply the writes to the navigator's `Shortcuts` in order). Nothing in
  `trs_client` consumes them yet (no UI driver, as before).
- Client-kept structs: none new.

**Not run**
- No T3 dump of the options points against vanilla's `SetPosition` lines (owed in the final probe pass, as 9c4c/9c5b/9c6).
- No C# build (no C# changed), no probe, oracle, sweep or play test.

**Gaps and open questions**
1. The `Shortcuts` writes are out values: until the caller applies them, the options pages read the start values (5 buttons,
   feature 0), as in 9c6 gap 6. The options pages' gamepad link points are now produced; the caller applies them in 10a.
2. The menu tail's gamepad lines (Main.cs 52244-52739: eight SPECIALFEATURE writes and four `MenuItemPositions` groups in the
   colour picker, volume and background slider blocks) and `DrawMenu`'s 2000 point (52941) are DEFERRED, not ported here: the
   frame has no `MenuItemPositions` output and the tail's hover is the draw's own. Decision wanted: port them in a small 9c6c
   (add `menu_item_positions` to `MenuFrame` and the eight writes to `menu_tail_a.rs`, with hand values at three UI scales), or
   let them ride with 10a's menu caller. Recommend the first: they are the only menu gamepad lines left in the 9c6 scope.
3. Wide-text layouts (German, Polish, Italian/Spanish: `vector6.X` override and `zero.X = -40`) are ported as the draw computes
   them but not hand-checked in a test (the link positions use the same `anchor_r`/`off_r` as the draw).
4. The 2900 points are emitted in cut 1, before the category rows, so their list order differs from vanilla's (no effect on
   the navigator: each id is written once).
5. Vanilla quirk kept: the right loop covers `num13` rows only (17 for category 0), so row 17 (the empty label at cs 698) gets no
   point; 2930 + k is therefore 12 for category 0.

**Vanilla differences:** none intended.

**Handoff**
- Next: the open decision in gap 2 (9c6c for the menu tail, or 10a). After that the 9c7a `UIGamepadHelper` strips (page 1005's
  neighbours and the creative snap points) as in 9c6's handoff.
- 10a's caller applies `IngameOptionsOut::link_points`, `IngameOptionsOut::shortcuts` and `MenuFrame::shortcuts` in order.

## 9c6c status (2026-12-17)

Code commit 5532c7a (explicit paths). This status: a second commit. Scope as the split row and the 9c6b gap 2: the menu tail's
gamepad lines (`Main.cs` 52244-52739: the eight `OPTIONS_BUTTON_SPECIALFEATURE` writes and the `MenuItemPositions` adds of the
colour picker, the volume sliders and the background slider) and `DrawMenu`'s point 2000 (52938-52941). Outputs only, in
`trs_ui`; no snapshot, no input bit, no CALL op, no command kind, no dependency (trs_ui does not depend on trs_input). `pristine/`
not edited. No C# touched (no build script run), no FNA read (not needed). No probe, oracle, sweep or play test run.

**Files**
- `rust/crates/trs_ui/src/menu.rs`: `MenuFrame::menu_item_positions: Vec<[f32; 2]>` and `MenuFrame::link_points:
  Vec<LinkPointOut>` (new); the same two fields on `FrameCtx`; `menu_frame_with` fills them (empty where nothing is added).
- `rust/crates/trs_ui/src/menu_tail_a.rs`: `TailInput::global_time_hourly` (new, `Main.GlobalTimeWrappedHourly`, default 0);
  helpers `bar_centre` (`position + ColorBar.Size() / 2f`) and `value_bar_centre` (`valuePosition - ColorBar.Size() * (0.5, 0)`);
  `colour_picker` (hue, saturation, luminosity, and the alpha of mode 252), `volume_sliders` (music, sound, ambient) and
  `background_slider` add their centres and write `ShortcutsOut::OptionsButtonSpecialFeature` in the branch the C# writes it.
- `rust/crates/trs_ui/src/menu_tail_b.rs`: the item row add (52879, `if (!array && !array2)`), then point 2000 after the row loop,
  before the row scale loop (52938-52941), as `LinkPointOut { id: 2000 }`. Module doc comment: `point_tests` (6 tests).

**Sites (every `SetPosition` and `MenuItemPositions.Add` and `OPTIONS_BUTTON_SPECIALFEATURE` write of `Main.cs` 52000-52941)**

| file:line (pristine) | what | enclosing | Rust | status |
|---|---|---|---|---|
| Main.cs 52244 | SPECIALFEATURE 5 (hue) | colour picker, hover or grab 1 | `menu_tail_a.rs` `colour_picker` | DONE |
| Main.cs 52261 | add (hue bar centre) | colour picker | `bar_centre` | DONE |
| Main.cs 52278 | SPECIALFEATURE 6 (saturation) | colour picker | `colour_picker` | DONE |
| Main.cs 52295 | add (saturation) | colour picker | `bar_centre` | DONE |
| Main.cs 52317 | SPECIALFEATURE 7 (luminosity) | colour picker | `colour_picker` | DONE |
| Main.cs 52334 | add (luminosity) | colour picker | `bar_centre` | DONE |
| Main.cs 52356 | SPECIALFEATURE 8 (alpha, mode 252) | colour picker, `menuMode == 252` | `colour_picker` | DONE |
| Main.cs 52373 | add (alpha, mode 252) | colour picker | `bar_centre` (inside the mode 252 block) | DONE |
| Main.cs 52635 | add (music, `valuePosition` y 332) | volume sliders (`flag2`) | `value_bar_centre` | DONE |
| Main.cs 52639 | SPECIALFEATURE 2 (music) | `inBar \|\| rightLock == 3` | `volume_sliders` | DONE |
| Main.cs 52647 | add (sound, y 362) | volume sliders | `value_bar_centre` | DONE |
| Main.cs 52651 | SPECIALFEATURE 3 (sound) | `inBar \|\| rightLock == 2` | `volume_sliders` | DONE |
| Main.cs 52659 | add (ambient, y 392) | volume sliders | `value_bar_centre` | DONE |
| Main.cs 52663 | SPECIALFEATURE 4 (ambient) | `inBar \|\| rightLock == 4` | `volume_sliders` | DONE |
| Main.cs 52735 | add (background, `(sw/2 - 40, 412)`) | background slider (`flag3`) | `background_slider` | DONE |
| Main.cs 52739 | SPECIALFEATURE 1 (background) | `inBar \|\| rightLock == 2` | `background_slider` | DONE |
| Main.cs 52879 | add (item row, `!array && !array2`) | item rows (tail part 2) | `menu_tail_b.rs` row loop | DONE (not in the 9c6c list; needed for 52938, see gap 1) |
| Main.cs 52941 | SetPosition(2000, centre + orbit) when the list is empty | `DrawMenu` end of the tail | `menu_tail_b.rs` `run_tail_b` | DONE (as `LinkPointOut`; the caller applies it) |
| GamepadMainMenuHandler.cs 27 | SetPosition(2000, the same orbit) when `!CanRun` | handler `Update` (before the draw) | `trs_input` `main_menu_handler.rs` | DEFERRED 10a: the handler is in trs_input and has its own `menu_item_positions` (`Vec<(f32, f32)>`); not changed here |

Every site of the tail is DONE; nothing in the tail is gated by mode. The tail runs for every frame of the menu, as in vanilla,
so the picker, slider and row adds appear in whatever mode their branch is set (`show_colour_picker`, `flag2`, `flag3`, the item
rows). Modes whose chain is not ported (`unhandled_mode`) have no rows and so only add what their own layout asks for.

**Hand values** (1920 x 1080, English, the recorded textures ColorBar 178 x 16 and ColorSlider 11 x 25, `widgets_textures.txt`;
Hue is taken as ColorBar's size in the fixture, as the 8g1i tests do; the Hue size itself is not re-measured here):
- Colour page (mode 25, `aux_y2` 320; `num53 = 960 - 89 = 871`): bar centres `(num53 + 89, row + 8)` at rows 320, 346, 372:
  (960, 328), (960, 354), (960, 380). Mode 252 adds (960, 406) at row 398. Stored values at UI scales 1.0, 1.5 and 2.0 are these
  times the scale (`stored`, the handler's `Position * UIScale`, cs 71).
- Volume (mode 26, `x = 960 - 40 + 37 = 957`, `num82 = 320`): value positions `(957, 332)`, `(957, 362)`, `(957, 392)`; the
  list entries are `pos - (89, 0)`: (868, 332), (868, 362), (868, 392). The existing mode 26 drag test already hits (868, 332).
- Background (mode 28, `num91 = 400`, `valuePosition` (920, 412)): entry (831, 412).
- Point 2000 (mode 888: no rows, no picker): `GlobalTimeWrappedHourly` 0 gives `(960 + 30, 540 + 20) = (990, 560)`; stored
  (990, 560), (1485, 840) at 1.5, (1980, 1120) at 2.0. At 0.125 hours: cos(pi/4) = 0.70710678 and sin(pi/2) = 1, so
  (981.213, 575) (stored 1.5: 1471.82, 862.5).

**Tests** (`timeout 100 cargo test --release --lib -p <crate>`)
- `trs_ui`: 1205 passed, 0 failed (1199 before; +6 in `menu_tail_b::point_tests`: the colour page centres at three scales and
  the mode 252 alpha centre, the hue and luminosity hovers (5, 7), the volume centres and feature 2, the background centre and
  feature 1, point 2000 at 0.125 h, point 2000 at 0 h). The existing tests pass unchanged (the new outputs are empty or unused there).
- `trs_input`: 642 passed, 0 failed, 4 ignored (unchanged). `trs_client`: 158 passed, 0 failed (unchanged).
- `cargo build --release --workspace` (from `rust/`): exit 0.

**Caller inputs and outputs**
- Inputs: `TailInput::global_time_hourly` (new; the caller sets `Main.GlobalTimeWrappedHourly`; left at 0 it puts point 2000 at
  the same place as vanilla's time 0 only). No caller in trs_client builds `TailInput` yet (no UI driver before 10a).
- Outputs: `MenuFrame::menu_item_positions` (pre-`UIScale`, the C# argument; the handler multiplies by `UIScale`),
  `MenuFrame::shortcuts` (the picker, slider and background writes come in the order of the C# writes, after the 9c6b mode 17
  write), `MenuFrame::link_points` (point 2000, convert with `UiLinkNavigator::set_position(out, id, position, ui_scale)`, 9c4c).
- Client-kept structs: none new.

**Not run**
- No T3 dump of these positions against vanilla's `SetPosition` and `Add` lines at three UI scales (the probe has no hook for the
  menu tail's lists yet; owed in the final probe pass, as 9c4c, 9c5b, 9c6 and 9c6b).
- No C# build (no C# changed), no probe, oracle, sweep or play test.

**Gaps and open questions**
1. The item row add (52879) is outside the 9c6c list, and I added it: vanilla's point 2000 is set only when the list is empty,
   and the rows are the list's last entries, so without them point 2000 would be set in every row menu. Say if you want it
   left to 10a instead.
2. The hue size is the fixture's ColorBar size (178 x 16), not a measured `TextureAssets.Hue` size; the picker's centres depend
   on it (`num53` and the `+ 8` in y). Measure it with the texture dump before the T3 run.
3. `GamepadMainMenuHandler.Update` also sets point 2000 when `CanRun` is false (cs 27); the handler (trs_input) owns that line and
   its own list. Its `!CanRun` branch and this tail point 2000 write the same id; the caller must apply the one the frame wants
   (vanilla writes both, the second wins). Not decided here.
4. `TailInput::global_time_hourly` is a new caller input; its default 0 is a fixture value, not the game's clock.

**Vanilla differences:** none intended. The item-row add and point 2000 are the same arithmetic as the C# (float order kept:
`(y + half * scale) + offset`, and `sin(t * 2pi * 2)`).

**Handoff**
- The menu tail's gamepad lines are done. The 10a caller applies `MenuFrame::shortcuts` in order, `MenuFrame::link_points` with
  `set_position`, and feeds `menu_item_positions` to `main_menu_handler.rs` (its `Vec<(f32, f32)>` takes the `[f32; 2]` list).
- Open for the caller: gap 3 (which point 2000 the frame keeps), and the texture sizes (gap 2) for the T3 run.

## 9c7a status (2026-12-17)

Code commit 45d1c47 (explicit paths). This status: a second commit. Scope as the split row 9c7a: `UIGamepadHelper.cs` 1-369
(strips, grids, pairing, `RemovePointsOutOfView`, `MoveToVisuallyClosestPoint`, `KeepCurrentPointInRangeAfterGridScroll`) and
`UICharacterCreation.cs` 2029-2370 (`SetupGamepadPoints`, `MoveToVisuallyClosestPoint`, `TryMovingCategory`, `GetAndSet`,
`SortPoints`, the HSL colour helpers) with `SetPitchSlider_GamePad` (665-683), `RemapPitchSliderKnob` (672-676) and `UpdateHSL_H/S/L`
(1079-1095). No vanilla change, no snapshot, no input bit, no CALL op, no command kind, no dependency (std and `terraria_rs`
only). `pristine/` not edited. No C# built or run; no FNA read (not needed). `trs_ui` not touched.

**Files**
- `rust/crates/trs_input/src/gamepad_helper.rs` (new, about 620 lines with tests): `ElementPoint` (`name`, `id`, `position`: the
  fields of vanilla's `SnapPoint` that the code reads), `ClipRect`, `PointCtx` (`ui_scale`, `mouse`, `using_gamepad_ui`,
  `current_point`), the trait `PointStore` (`point`, `point_mut`, `write_position`), and the helpers. `Grid` (cols, rows, cell ids).
  Functions: `make_link_point`, `get_link_point`, `try_make_link_point`, `ordered_points_by_category`, `create_strip_vertical`,
  `create_strip_horizontal`, `vertical_strip_from_category`, `create_point_grid`, `pair_left_right`, `pair_up_down`,
  `link_vertical_strips`, `link_vertical_strip_right_side_to_single`, `link_horizontal_strip_bottom_side_to_single`,
  `link_horizontal_strip_up_side_to_single`, `link_vertical_strip_bottom_side_to_single`, `remove_points_out_of_view`,
  `cull_points_out_of_element_area`, `closest_point_of_ids`, `closest_point_in_range`, `try_moving_back_into_creative_grid`,
  `keep_current_point_in_range_after_grid_scroll`, `distance`, `between`, `invariant`.
- `rust/crates/trs_input/src/pages_char_create.rs` (new, about 690 lines with tests): `CategoryId` (0-9, `COUNT` 10),
  `BACK_BUTTON_COMMAND` (7), `CharCreateInput`, `CharCreateOut`, `get_and_set`, `setup_gamepad_points`, `try_moving_category`,
  `remap` (clamped), `remap_pitch_slider_knob`, `PitchSliderState`, `set_pitch_slider_gamepad`, `HslSliderId`,
  `update_hsl_slider`, `scaled_hsl_to_rgb`, `rgb_to_hsl` (port of `Main.rgbToHsl`), `rgb_to_scaled_hsl`.
- `rust/crates/trs_input/src/lib.rs`: the two module lines.

**Interface (what the caller supplies)**
- `PointStore`: the navigator's `Points`. `point_mut` finds the point in its page's `LinkMap` (page 1004 holds 3000-4999, registered
  by `UILinksInitializer.cs` 1903-1906). `write_position` writes the position at once. The navigator's deferred `set_position`
  (`NavigatorOut`, `link_navigator.rs` 803) does NOT satisfy this (C# writes at once and the closest-point read follows in the same
  call): 10a needs an immediate write on `UiLinkNavigator` (not added here; the test store is `MapStore`).
- Screen snap points: `trs_ui`'s `ElementTree::get_snap_points(root)` (`tree.rs` 323) returns `SnapPoint { name, id, position }` in
  tree order: the caller maps each to `ElementPoint` one to one. `_pitchSlider.GetSnapPoint` is `tree.get_snap_point(pitch_slider)`
  (`CharCreationScreen::pitch_slider` in `creation_cloth.rs`, pub(crate)); the hair container clip is `list::clipping_rectangle(tree,
  hair.container, device)` (`list.rs` 211, returns `[x, y, w, h]`). Picker: `CharCreationState::selected_picker` (`usize`, the
  `category` module values match `CategoryId`). Pitch: `state.pitch_amount`, `player.voice_pitch_offset`. HSL: `state.current_hsl`.
  `Main.Hairstyles.AvailableHairstyles.Count`: `CreationInput::hairstyles` (the caller's list).
  **trs_ui exposes all of this already; no trs_ui change was needed or made.** The screen's `tree()` accessor and the pub(crate)
  node fields are read by the caller in the same crate only (`pitch_slider` and `hair.container` are `pub(crate)`): 10a's caller
  inside `trs_ui` (or a `trs_ui` accessor) reads them. This is the one gap to close at 10a (a `pub` accessor, not added here).
- `CharCreateInput { snap_points, pitch_slider, hairstyles_clip, hair_count, picker }`; `PointCtx` for the globals.
- Outputs: `CharCreateOut { back_button_command (7), found (_foundPoints in order), change_point }`. The caller writes
  `Shortcuts.BackButtonCommand` and calls `ChangePoint(change_point)`. `try_moving_category` returns the new picker; the caller
  runs `SelectColorPicker` (the existing `UiCall::CharacterCreationTryMovingCategory(direction)` from 9c2 is the call site).
- `set_pitch_slider_gamepad(state, using_gamepad, dead_zone_x, stick_x)`: `stick_x` is `PlayerInput.GamepadThumbstickLeft.X`,
  `dead_zone_x` `CurrentProfile.InterfaceDeadzoneX`. `update_hsl_slider(id, hsl, dead_zone_x, stick_x)` returns the new HSL; the
  caller applies `scaled_hsl_to_rgb` and the picker/hex update (the rest of `UpdateHSLValue`, trs_ui).
- Client-kept structs: none new. `PitchSliderState` and the HSL triple are the caller's values, copied in and out.

**Tests** (`timeout 100 cargo test --release --lib -p trs_input`: 668 passed, 0 failed, 4 ignored; 642 before; +26 new)
- gamepad_helper (13): vertical and horizontal strips (ids, unlink ends, pairs); strips from an empty list and the category
  strip (None when absent); category order by Id (stable); a 5-point grid in 2 columns with a missing last cell, neighbours, the
  outer ends (left, top, right, bottom); strips with an offset (the C# overwrite order: 20.left ends at 11, 12.right at 21);
  strip-to-single links (the descending loops leave the single's Up/Down at the first point); `RemovePointsOutOfView` at scale 1 and
  2, inclusive edges; the cull is the same code; the closest point with a tie (first wins), an empty list and a missing ID (no
  change); closest in range (inside: nothing; missing ID: nothing); back into the grid (gamepad on/off, at/after current_id); grid
  scroll (a cell, the extra row through `Up`, outside); distance and between.
- pages_char_create (13): the link layouts of four pickers, hand-derived from the C# branches with the line cites in the test
  comments: CharInfo (8 points, cs 2081-2102), default (the Shoes tab: Low 3040-3042 and Middle 3020-3022, cs 2155-2198), Clothing
  (pitch 3060, Low 3040-3042, Preview 3043-3047, Middle, cs 2199-2296; 17 points), HairStyle (cs 2103-2154, three buttons); culling
  of the hair buttons by the clip (ids 0 and 2 kept); every tab gives the 2 ends first and, with the current point missing, the
  closest middle point (3022 at the mouse position); no change without the gamepad UI; `TryMovingCategory` both ways and the
  `(int)(x + d) % 10` remainder; the knob rounds ties to even (0.525 gives 0.5, 0.53 gives 0.55); `SetPitchSlider_GamePad` over 20
  stick values (-0.95..0.95, exact in f32): no change inside the dead zone, `pitch = 2 * (0.35/60) * t * sign` outside, the knob
  stays at 0.5 so the voice offset stays 0, the cooldown is 3; the hand value at x = 0.95 is 0.0108889; the non-gamepad case;
  HSL: black gives (38, 38, 38), (h 0, s 1, l 0.5) gives (255, 38, 38), green gives (38, 255, 38); `rgb_to_scaled_hsl` of red
  gives (0, 1, 0.35/0.85), black and white clamp; the round trip of red; the HSL slider moves the chosen component by
  `0.35/60` and clamps.

**Build:** `cargo build --release --workspace` (from `rust/`): finished, no error; no warning from the two new files.

**Not run**
- No T3 probe. The brief's probe extension was not done: the C# `UiLinkProbe` builds fixture screens through `Main` and does not
  construct `UICharacterCreation` (its `Recalculate` needs the laid-out elements and the hair list). Not extended; the Rust
  fixtures are the check for now. The probe run owed at the final probe pass (as 9c4c-9c6c).
- No C# build (no C# changed), no oracle, no sweep, no play test.

**Gaps and open questions**
1. `PointStore::write_position` must be immediate; the navigator's deferred path does not satisfy it (see Interface). 10a adds it.
2. The `CharCreationScreen` fields for the pitch slider node and the hair container are `pub(crate)`; a `pub` accessor is needed for
   a caller outside `trs_ui` (10a). Not added (not a trivial accessor for a crate boundary; decide at 10a).
3. `Invariant.Assert` prints `Invariant Failed: ...` to stderr and goes on, as the release build does (`invariant`). Vanilla's
   `Trace.Assert` path (assertions enabled) is not reproduced.
4. Vanilla panics kept as panics: `list2[list2.Count - 1]` when the hair culling leaves nothing (`HairStyle`); `strip[^1]` on an empty
   strip; the pitch point `uILinkPoint4` being null in the clothing tab (C# NullReferenceException); `Points[up]` for a negative `Up`
   in the grid scroll. None is reached by the tests; 10a's caller sees the same crash as vanilla if it happens.
5. The C# `List.Sort` is unstable; the port's sort is stable. Equal IDs within one name would order differently; the screen's
   snap IDs are distinct within each name (SetSnapPoint ids 0..n per name), so no difference is expected.
6. `rgb_to_hsl` is a copy of `trs_ui`'s `slot.rs` `rgb_to_hsl` (trs_input cannot depend on trs_ui). Two copies; a later stop can
   move the shared one to `terraria_rs` (noted, not done).
7. `GetHSLSliderPosition` (cs 1098-1106) and the colour application in `UpdateHSLValue` are not here (trs_ui side, already ported
   there); the 1000-1008 slider `Func`s are 9c8a.

**Vanilla differences:** none intended. The HSL and pitch arithmetic keep C#'s float order (`luminosity * 0.85 + 0.15`,
`value1 + (value2 - value1) * amount`, `(float)Math.Round` ties to even).

**Handoff to 9c7b (UICharacterSelect, UIWorldSelect, UIWorldCreation, UIWorldCreationAdvanced, the secret seeds list, the world load squiggle)**
- Reuse `gamepad_helper` (strips, grids, `closest_point_of_ids`, `PointStore`) and the `get_and_set` pattern from `pages_char_create`.
- The world screens' points are 3000+ too (`UIWorldLoad` 3000 is on page 1004), so the same `PointStore` applies.
- Take the element positions as `ElementPoint` lists (the caller maps `tree.get_snap_points`), as here.
- Gap 1 (the immediate `write_position`) and gap 2 (the screen accessors) are the first items for 10a's caller.

## Open items at 9c7a (coordinator, 2026-12-17)
- Vanilla crash paths are kept as panics (empty hair cull, empty strip[^1], null pitch point, negative Up in grid scroll; also `set_position` on an unregistered id and nested page changes). The user chose "don't crash" for the lock-on case (9f1 answer 3): ask at the close-out whether panics here should become no-ops (a vanilla difference) or stay.
- `PointStore::write_position` must write immediately (C# `SetPosition` does and the closest-point read follows); the navigator's deferred NavigatorOut path does not: 10a needs an immediate write on `UiLinkNavigator`.

## User answers on the 9c4c gaps (2026-12-17) and sub-step list now 37
1. **"Port now":** the unported inventory draw parts are ported as vanilla, with their link point producers for pages 0, 3, 8, 16 and 19: the page icons (305-307), loadout buttons (312+), PvP icons (1550), defense counter (1557), emote bubbles button (309), bestiary icon (310), the EquipPage 2 buffs (9000+), the advisor (1570), (and stack-to-chests 301 on page 0). Built as **9c4d** (the name 9c4c2 was already used for item 2/3 below).
2. **"Yes, do it":** the gamepad point in the slot draw (`link_point_id`, -1 = none) wired from `slot_link_point`/`GetGamepadPointForSlot`: DONE in 9c4c2 (25 literals in `trs_ui`, not 42).
3. No `gamepad_links` gate (matches vanilla); the owed fixture tests for the info, builder and side-icon records: DONE in 9c4c2.
Sub-step list in build order is now 37: ... 9c4a, 9c4a2, 9c4b, 9c4c, 9c4c2, 9c4d, 9c5, 9c5b, 9c6, 9c6b, 9c6c, 9c7a, 9c7b, 9c8a, 9c8b, 9f2 (with the follow-ups 9e follow-ups, probe runs A/B).

## 9c4d status (2026-12-17)

Code commit c87ef76 (explicit paths: `rust/crates/trs_ui/src/loadout_buttons.rs` new, `rust/crates/trs_ui/src/lib.rs` one line).
This status: a second commit. **Partial: only part A (loadout buttons) is done.** The other parts of 9c4d are NOT started (see
"Parts not done"). No vanilla change, no snapshot, no input bit, no CALL op, no command kind, no dependency. `pristine/` not
edited. No C# touched, so `tools/build-*.sh` not run. No probe, oracle, sweep or play test run. trs_input not touched.

**The list (per part; the C# is `pristine/Terraria/Main.cs` unless noted)**

| Part | Status | C# (lines) | Rust (module) | Link point(s) |
|---|---|---|---|---|
| A. loadout buttons (312+) | **DONE** (c87ef76) | `DrawLoadoutButtons` 42829-42886 | `loadout_buttons.rs` `draw_loadout_buttons` | 312, 313, 314 (centres) |
| B. page icons (305-307, page 8) | not started | `DrawPageIcons` (SetPosition 43704, 43716, 43728) | planned `inventory_icons.rs` | 305-307 |
| C. emote bubbles button (309) and bestiary icon (310), page 0 | not started | `DrawEmoteBubblesButton` 43271 (SetPosition 43318), `DrawBestiaryIcon` 43325 (43374) | planned `inventory_icons.rs` | 309, 310 |
| D. defense counter (1557), page 16 | not started | `DrawDefenseCounter` 43002 (SetPosition 43076) | planned `inventory_icons.rs` | 1557 |
| E. PvP icons (1550 and 1550 + i + 1), page 16 | not started | `DrawPVPIcons` 43556 (SetPosition 43609, 43685) | planned `equip_page_buffs.rs` or `inventory_icons.rs` | 1550, 1551+ |
| F. EquipPage 2 buffs (9000+), page 19; `BUFFS_DRAWN`, `BUFFS_PER_COLUMN` | not started | `DrawInventory` buff block (SetPosition 42225, Shortcuts 42233-42234) | planned `equip_page_buffs.rs` | 9000 + num28 |
| G. advisor (1570), page 16 | not started (its position block is the caller's: num41, num42) | `DrawInventory` 42308 | `achievement_advisor.rs` (draw exists) | 1570 |
| H. stack-to-chests (301), page 0 | not started | `DrawInventory` 42733 (SetPosition 42733 area; draw 42761) | planned, no ChestStack draw in trs_ui yet | 301 |

**Part A: what it is.**
- Main.cs 42829-42886. Vanilla's draw has no gate of its own (`DrawInventory` gates it); the port keeps that.
- Function: `draw_loadout_buttons(batch, assets, state: &mut LoadoutButtonsState, input: &LoadoutButtonsInput) -> Result<LoadoutButtonsOut, UiError>`.
- Input (`LoadoutButtonsInput`, each field with its C# source): `inventory_top` (parameter `inventoryTop`), `demon_heart_slot_available`
  and `master_mode_slot_available` (parameters; only the unused column height changes), `screen_width` (`screenWidth`),
  `inventory_scale` (`inventoryScale`, 0.85 as DrawInventory sets it, Main.cs 41904), `current_loadout` (`player.CurrentLoadoutIndex`),
  `mouse` (`MouseScreen.ToPoint()` = `(mouseX, mouseY)`, Main.cs 2830), `ignore_mouse_interface` (`PlayerInput.IgnoreMouseInterface`),
  `mouse_text` (`mouseText`), `mouse_left` and `mouse_left_release` (`mouseLeft`, `mouseLeftRelease`).
- Out (`LoadoutButtonsOut`): `mouse_interface` (`player.mouseInterface = true`, cs 42857), `play_tick_sound` (`DoStatefulTickSound`
  int version, Main.cs 3345: sound 12 when the flag moves onto a loadout), `hover_text` (`MouseText("Loadout N")`, en-US keys
  `Loadout1`-`Loadout3`), `switch_loadout` (`TrySwitchingLoadout(i)` on a click; NOT performed), `link_points` (three
  `LinkPointOut { id: 312 + i, position: centre }`, cs 42882).
- Client-kept state: `LoadoutButtonsState { mouse_over: i32 }` (`loadoutMouseOver`, default -1). This is a client-kept UI-only
  value (no snapshot field, no input bit).
- Draw ops: texture `Images/Extra_259` (`TextureAssets.Extra[259]`, cs 42838), frame `Texture2D.Frame(3, 3, frameX, i)` (Utils.cs
  1389: width / 3, height / 3), `frameX` 1 for the current loadout else 0, colour white, origin = frame size / 2, scale 1, at the
  button centre; hover adds frame (2, i) in `OurFavoriteColor` (255, 231, 69) (Main.cs 886).
- Not ported on purpose: `GetLoadoutColor` and the `Color.Lerp` of the hovered button (Main.cs 42847-42849): computed and never
  drawn in vanilla (the draw uses White and OurFavoriteColor), so no hue function is needed.
- Geometry check (cited in the code): screen 1152, inventory top 100: x = 1108, bar y 100, button i = (1112, 100 + 36 i, 32, 32),
  centres (1128, 116 + 36 i). XNA `Contains` (right and bottom outside).
- Texture size: the real `Extra_259` size is not in this checkout; the tests use a 96 x 96 fixture (3 frames of 32 x 32). The hand
  values are in the frame arithmetic, so they hold for any sheet of 3 x 3 frames, but the origin and source rectangles would change
  with the real size. Owed: check the real size once the asset path is loaded.

**Files**
- `rust/crates/trs_ui/src/loadout_buttons.rs` (new, about 330 lines with 10 tests).
- `rust/crates/trs_ui/src/lib.rs`: `pub mod loadout_buttons;`.

**Tests (`timeout 100 cargo test --release --lib -p <crate>`)**
- `trs_ui` lib: 1215 passed, 0 failed (1205 before, +10 `loadout_buttons::tests`): centres and ids; the stored values at 1.0, 1.5,
  2.0 (`(1128, 152)` -> `(1128, 152)`, `(1692, 228)`, `(2256, 304)`); optional rows do not move the buttons; idle draw records; hover
  text, sound and highlight; right and bottom edges; click asks for the switch and no sound when leaving; ignored mouse; an earlier
  mouse text suppresses the text only; current-loadout frame column.
- `trs_client` lib: 158 passed, 0 failed (unchanged; no caller uses the new module yet).
- `cargo build --release --workspace` (from `rust/`): finished, exit 0.

**Not run:** probes (the T3 dump of these producers against vanilla's `SetPosition` lines, owed in the final probe pass), C# builds
(no C# changed), oracle, sweep, play test.

**Caller inputs and outputs (for 10a; the call order)**
1. Each frame, inside `DrawInventory`'s own gate (vanilla's call site, Main.cs 42885-42886 area), build `LoadoutButtonsInput` from
   the Main and player fields above (mouse from `Main.mouseX/mouseY`, `mouseText` and `mouseLeft`/`mouseLeftRelease` at that point
   of the frame, because vanilla reads them in order).
2. `draw_loadout_buttons(batch, assets, &mut state, &input)`.
3. If `out.mouse_interface`: set `player.mouseInterface`. If `out.hover_text`: `MouseText` (and set `mouseText = true`).
   If `out.play_tick_sound`: `SoundEngine.PlaySound(12)` (8h). If `out.switch_loadout`: `player.TrySwitchingLoadout(n)` (the player
   sim's command path, plan 70).
4. For each `out.link_points`: `trs_client::link_points::link_points_to_navigator(&link_points, &mut nav, ui_scale)` (trs_client,
   9c4c2) so that `UILinkPointNavigator.SetPosition` stores `position * UIScale`.
5. Client state: keep `LoadoutButtonsState` across frames.

**Parts not done (9c4d continues; the next stop is this list, in this order: B, C, D, E, F, G, H)**
- The C# line ranges and SetPosition lines are in the table above. Each part needs its own input struct (every field with its C#
  line), out values (clicks as out values, sounds as out values), the draw ops (texture names: `Images/UI/...` or `Images/Extra_N`
  as the neighbouring draws name them), the client-kept state and a test set at 1.0, 1.5, 2.0 with hand-derived records.
- Parts B-E need the page icon and PvP textures; F needs the buff textures (`TextureAssets.Buff`) and the EquipPage 2 buff loop
  (Main.cs 42180-42240, not read yet); G needs the DrawInventory position block (num41, num42) as an input (decision needed:
  pass them as the advisor's inputs, as 9c4c said); H needs `TextureAssets.ChestStack` (4 frames) and the `QuickStackAllChests`
  and mode-cycle out events (`Player.Settings.CycleQuickStackMode`, sounds 12 and 10, `SaveSettings`).
- None of B-H needs a snapshot field, a new command kind or an input bit so far (the reads listed are inputs of the draw).
  No STOP condition was hit; I stopped for the size of the pass, not for a blocker.

**Gaps and open questions**
1. The real `Extra_259` size (see Files above): checked against the asset once a loaded asset set exists.
2. The loadout buttons' `switch_loadout` is an out value, so the click is performed by the caller. Vanilla does not reset
   `mouseLeftRelease` in this block (cs 42866-42869); the port does not either, as vanilla.
3. The records are unconditional (no gamepad guard), as 9c4c decided.

**Vanilla differences:** none intended.

**Handoff**
- Next: parts B-H of 9c4d, in the order above. Part A is complete and tested; its caller steps are listed above for 10a.

## 9c4d-F status (2026-12-17)

Code commit 5817385 (explicit paths: `rust/crates/trs_ui/src/equip_page_buffs.rs` new; `inworld.rs` one word (`fn draw_buff_icon`
made `pub(crate)`); `link_points.rs` two `ShortcutsOut` variants; `lib.rs` one `pub mod` line, staged alone). This status: a
second commit. Scope: part F of the 9c4d split (EquipPage 2 buffs, `Main.cs` 42200-42252). No vanilla change, no snapshot, no
input bit, no CALL op, no command kind, no dependency. No C# touched. No probe, oracle, sweep or play test run.

**What it is.**
- Function: `draw_equip_page_buffs(batch, assets, fonts, layout: &EquipBuffsLayout, player: &BarPlayer, ui: &BarsUi, alpha: &mut [f32; 44], handler_text, labels, is_melee) -> Result<EquipBuffsOut, UiError>`.
- Reuse: the icon is `inworld::draw_buff_icon` (vanilla `DrawBuffIcon` 44222, 8c2a), now `pub(crate)`. Its time text, alpha, hover, mouse
  interface and right-click request (`BuffsOut::remove_request`) are the same code as the resource-bar row. Nothing new was drawn.
- Layout (`EquipBuffsLayout`, each field with its C# line): `screen_width` (cs 42064, 42199: `screenWidth - 92 + 8`), `screen_height`
  (cs 42202-42214: rows 3 plus one per 630/680/730, +260 when `mapStyle == 1`), `map_style` (`mapStyle`), `inventory_y` (`num20`,
  cs 42065, 42198: `+ 247`).
- Column-major grid, 46 px steps, columns going left (cs 42221-42223).
- Out (`EquipBuffsOut`): `buffs` (`mouse_interface`, `remove_request` as out values, `hover_slot` = `num27`), `link_points`
  (`LinkPointOut { 9000 + k, (x + 30, y + 30) }`, cs 42225, unscaled), `shortcuts` (`BuffsDrawn(num28)`, then
  `BuffsPerColumn(num29)`, cs 42233-42234, written every time the block runs), `hover` (`BuffHover { slot, buff_type,
  banner_mouse_over (type 147, cs 42242), melee }` for `MouseTextHackZoom`, cs 42235-42252; the name and tooltip are the caller's).
- Client-kept state: `alpha` (`buffAlpha`, 44 entries): each drawn slot is raised to at least 0.65 (cs 42227-42230).

**Tests** (`timeout 100 cargo test --release --lib -p trs_ui`): 1234 passed, 0 failed (7 new in `equip_page_buffs::tests`):
grid and link points at 1.0, 1.5, 2.0 (8 buffs; 9000 at (1098, 377), 9007 at (1052, 423); stored 2.0 of 9007 is (2104, 846));
row thresholds for screen heights 864, 700, 600 with and without map style 1 (rows 6, 5, 3, 3, 6, 6); no buff writes the
Shortcuts and no link point; drawn slots at 0.65, others kept; hover record and right-click removal; banner flag and melee choice;
ignored mouse gives no hover but keeps the points. Fixture: buff textures 32 x 32 (`Images/Buff_N`); the real sizes are not in this checkout.
`cargo build --release --workspace`: exit 0.

**Not run:** the T3 dump of these points against vanilla's `SetPosition` lines (owed in the final probe pass, as 9c4c-9c6), the
draws against vanilla, C# builds (no C# changed).

**Caller inputs and outputs (for 10a).** Inside `DrawInventory`'s `EquipPage == 2` branch, after the misc equipment grid:
1. Build `EquipBuffsLayout` from `screenWidth`, `screenHeight`, `mapStyle` and `num20`; build `BarPlayer`, `BarsUi` and `BarLabels`
   as the resource bar does (8c2a); `buffAlpha` is kept across frames.
2. `draw_equip_page_buffs(...)`.
3. If `out.buffs.mouse_interface`: `player.mouseInterface = true`. If `out.buffs.remove_request = Some(slot)`: `TryRemovingBuff`
   (not performed here; the sim command is missing, as in 8c2a).
4. For each `out.link_points`: `link_points_to_navigator(...)` (trs_client, 9c4c2), so that `SetPosition` stores `position * UIScale`.
5. For each `out.shortcuts`: write `Shortcuts.BUFFS_DRAWN` / `BUFFS_PER_COLUMN` (trs_input navigator state).
6. If `out.hover`: `bannerMouseOver = true` when `banner_mouse_over`; `MouseTextHackZoom(name, [-10, 0,] tooltip)` with
   `melee` choosing the form; the name and tooltip from `Lang.GetBuffName` and `GetBuffTooltip` (the tooltip layout is `buff_tooltip.rs`).

**Gaps and open questions**
1. `meleeBuff` and the buff text handlers are inputs (`is_melee`, `handler_text`): no table for `meleeBuff` exists in trs_ui or terraria_rs
   yet; the caller must supply it (or a sub-step ports the table).
2. The real `Images/Buff_N` sizes are not in this checkout; the fixture is 32 x 32.
3. `num20` is the caller's (the `DrawInventory` local `174 + mH` minus the row term, Main.cs 42033-42034, not computed here).
4. `ShortcutsOut` gained two variants (a shared enum, 9c4c). No other match on it is exhaustive, so nothing else changed.

**Vanilla differences:** none intended.

**Handoff.** Part F is complete and tested. Remaining 9c4d parts: B, C, D, E, G, H (H is in progress in another agent's
`stack_to_chests.rs`, uncommitted at the time of this commit; `lib.rs` still carries its line uncommitted).

## 9c4d-GH status (2026-12-17)

Code commit e06337a (explicit paths: `rust/crates/trs_ui/src/achievement_advisor.rs` edited, `rust/crates/trs_ui/src/stack_to_chests.rs` new,
`rust/crates/trs_ui/src/lib.rs` one line `pub mod stack_to_chests;`; the commit holds only that line, not the other agent's `equip_page_buffs`
line). This status: a second commit. Parts G and H of 9c4d. No vanilla change, no snapshot, no input bit, no CALL op, no command kind, no
dependency. `pristine/` not edited. No C# touched, so the C# build scripts were not run. No probe, oracle, sweep or play test run.

**G. Advisor link point 1570 (page 16), `achievement_advisor.rs`.** Main.cs 42300-42316 (`DrawInventory`'s slot loop).
- The position block is the caller's, passed in as `AdvisorSlotIn { num41, num42, inventory_scale, is_advisor_row, can_draw_above_coins }`:
  `num41 = screenWidth - 64 - 28` (42303), `num42` after the `num35` add for slots above 2 (42305-42309), `inventoryScale` (0.85), the
  row test `num39 == num38`, and `CanDrawAboveCoins` (use `can_draw_above_coins`).
- `inventory_card_position`: `(num41 - 10 - 47 - 47 - 14 - 14, num42 + 8)`, the `DrawOneAchievement` argument (large false, the existing
  `draw_one`).
- `inventory_link_point`: `Some(LinkPointOut { id: 1570, position: card + 20 * inventoryScale })` when `is_advisor_row && !can_draw_above_coins`
  (the vanilla gate, 42308), else `None`. Recorded even when no card shows (vanilla sets it regardless of `DrawOneAchievement`'s output).
- Tests (5 new): hand values at screen 1152 (`num41` 1060, `num42` 108: card (928, 116), point (945, 133)); stored at UI scales 1.0, 1.5, 2.0
  (945,133 / 1417.5,199.5 / 1890,266); screen 1280 (point x 1073); other rows and the above-coins layout record nothing; the record stays when
  every card is done.

**H. Stack to chests (id 301, page 0), `stack_to_chests.rs` (new).** Main.cs 42730-42766, with the C# helper `DoStatefulTickSound` (3333).
- Function: `stack_to_chests(batch, assets, &mut StackToChestsState, &StackToChestsInput) -> Result<StackToChestsOut, UiError>`.
- Input (`StackToChestsInput`, each field with its C# line): `mouse` (`mouseX/mouseY`), `mouse_left`, `mouse_left_release`, `mouse_right`,
  `mouse_right_release`, `ignore_mouse_interface` (`PlayerInput.IgnoreMouseInterface`), `pending_actions` (`LocalPlayerHasPendingInventoryActions()`),
  `mouse_text` (`mouseText`), `chest` (must be -1), `npc_shop` (must be 0).
- Client-kept state (`StackToChestsState`): `mouse_over` (`allChestStackHover`, the tick flag) and `mode` (`Player.Settings.StackToChestsPreferredMode`,
  a static setting: this draw cycles it in-frame, and the host loads it from the settings at start and saves it when `save_settings` is set).
- Out (`StackToChestsOut`), in vanilla's order: `quick_stack_all_chests` (`player.QuickStackAllChests()`, NOT performed; the host calls it),
  `clear_mouse_left_release`, `sounds` (12 for the click, 10 for the cycle, 12 for the hover tick, in that order), `cycled_mode` and
  `save_settings` (`CycleQuickStackMode` then `Main.SaveSettings()`), `clear_mouse_right_release`, `mouse_interface`, `hover_key`
  (`GameUI.QuickStackToNearby` or `GameUI.SmartStackToNearby`, chosen after the cycle; only when `!mouse_text`), `link_point` (301), `drawn`.
- Link point: `(498 + w * 0.75, 244 + h * 0.75)` with `ChestStack_0`'s size, in the gate, before the hit test (recorded whether or not hovered).
- Draw: `Images/UI/ChestStack_N` at (498, 244), white, scale 1, full texture; `N = hovered + 2 * mode` (after the cycle), as `num80 += (int)mode * 2`.
- Hit test: inclusive on both edges, size of `ChestStack_0`, off with `IgnoreMouseInterface` or pending actions.
- Tests (6 new): the link point at 1.0, 1.5, 2.0 (fixture 40 x 40: (528, 274), (792, 411), (1056, 548)); inclusive edges (538, 284 in; 539 out);
  idle draw (frame 0, no sound); click (quick stack, release cleared, sounds [12, 12], frame 1); right click (mode to smart, sounds [10, 12],
  frame 3, tooltip key smart, save); tick once and the tooltip yields to an earlier one; gates (chest, npc shop, ignore flag, pending actions).

**Decision taken: an out event for the click.** The brief asked to reuse an existing out event if one exists. None did: `grep` found
`CHEST_BUTTON_QUICK_STACK` (kind 8, the chest panel's button 2, `trs_client` senders) and `inworld.rs` `chest_button::QUICK_STACK`, but no
inventory-side `QuickStackAllChests` out value. So `quick_stack_all_chests: bool` is a new out value. The chest panel's button goes through
the command kind 8 path (not changed here); the host decides whether the inventory click uses that path or `QuickStackAllChests` directly.
Tell me if the inventory click should be a command kind instead (that would be a new kind: a stop).

**Files**
- `rust/crates/trs_ui/src/achievement_advisor.rs` (edited: `AdvisorSlotIn`, the three functions, 5 tests, the `LinkPointOut` import).
- `rust/crates/trs_ui/src/stack_to_chests.rs` (new, about 310 lines, 6 tests).
- `rust/crates/trs_ui/src/lib.rs`: `pub mod stack_to_chests;`.

**Tests**
- `timeout 100 cargo test --release --lib -p trs_ui`: 1234 passed, 0 failed (after the parallel agent's `equip_page_buffs` line was in the tree).
  One earlier run failed with a transient error while another agent was editing shared files; the rerun was green. The new tests: 18 passed for
  `achievement_advisor` and `stack_to_chests` together (11 new).
- `cargo build --release --workspace` (from `rust/`): finished, exit 0.

**Not run:** the link point dump against vanilla's `SetPosition` lines (301 and 1570) at three UI scales: owed in the final probe pass (no probe hook
for these records yet). No C# build (no C# changed). No oracle, sweep, play test.

**Caller inputs and outputs (for 10a; the call order inside `DrawInventory`)**
- Advisor (G): in the slot loop, for the advisor row: build `AdvisorSlotIn` from `num41`, `num42` (after the `num35` add), `inventoryScale`, the row
  test, and `can_draw_above_coins(screen_width, using_gamepad, steam_deck)`. Then `inventory_link_point(&s)` (if `Some`, convert with
  `LinkPointOut::stored(ui_scale)` into the navigator, as 9c4c says). The card draw: `draw_one(batch, assets, achievements, inventory_card_position(&s), false, &input)`
  under the same gate as vanilla's `DrawOneAchievement` call (the gate is `num39 == num38 && !CanDrawAboveCoins`, the same as `draws_inventory_card`).
- Stack to chests (H): after the chest panel and before the sort button (vanilla order: the stack block, then the sort block). Call
  `stack_to_chests(...)`; then apply: `mouse_interface` (`player.mouseInterface = true`); `clear_mouse_left_release` and `clear_mouse_right_release`
  (`mouseLeftRelease`, `mouseRightRelease` = false); each entry of `sounds` via `SoundEngine.PlaySound`; `quick_stack_all_chests` (`player.QuickStackAllChests()`,
  in the player command path); `cycled_mode` / `save_settings` (`Main.SaveSettings()` with the state's `mode` written to the settings); `hover_key` via
  `MouseTextNoOverride` (the caller fills the `{InputTrigger_InteractWithTile}` placeholder of the English text); `link_point` via `link_points_to_navigator`.

**Gaps and open questions**
1. The real `Images/UI/ChestStack_0..3` and `Images/Extra_*` sizes are not in this checkout: tests use fixtures (40 x 40 for the stack; 96 x 96 for part A). The hit
   box and the link point depend on the real `ChestStack_0` size: check once the asset set loads.
2. The inventory click is an out value (`quick_stack_all_chests`), see the decision above. Decision needed only if you want a command kind.
3. The English tooltip text has a placeholder (`{InputTrigger_InteractWithTile}`); the caller fills it from the bound key (the input layer, step 9).
4. The sort button (302, `inventory_sort_button`) does not clear `mouseLeftRelease` in the Rust port (vanilla does, Main.cs 42780 region); H does. Not changed here
   (it is outside this part): say if you want it fixed.

**Vanilla differences:** none intended.

**Handoff**
- G and H are done (compile and tests green). Parts B, C, D, E and F are the other agent's work (equip_page_buffs.rs is in the tree, not committed by me).
- For 10a: the call order above; the producer dump at three scales is owed in the final probe pass.

## 9c7b status (2026-12-17)

Code commit b7f868a (explicit paths). This status: a second commit. Scope as the split row 9c7b: `UICharacterSelect` 219-311,
`UIWorldSelect` 254-349, `UIWorldCreation` 1195-1378, `UIWorldCreationAdvanced` 507-535, `UIWorldCreationAdvancedSecretSeedsList`
449-462, the `UIWorldLoad` squiggle and `OnActivate` (point 3000). Plus the two 9c6 deferred rows that need 9c7a's helper:
`UICreativePowersMenu` (7 sites) and the `UICreativeInfiniteItemsDisplay` snap names (4 sites). No vanilla change, no snapshot,
no input bit, no CALL op, no command kind, no dependency (std and workspace crates only). `pristine/` not edited. `trs_ui` not
touched. No C# built or run (no C# changed); no FNA read (not needed).

**Files**
- `rust/crates/trs_input/src/pages_world_screens.rs` (new, about 520 lines with tests): `FIRST_POINT` (3000), `ListScreen`
  (`Characters`, `Worlds`: back command 1 or 2, the columns), `ListScreenInput`, `ListScreenOut`, `setup_list_screen`;
  `WorldCreateInput`, `WorldCreateOutput`, `setup_world_creation`; `AdvancedInput`, `SeedScreenOut`, `setup_advanced`,
  `setup_secret_seeds`; `world_load_activate`, `squiggle_offset`, `update_gamepad_squiggle`.
- `rust/crates/trs_input/src/pages_creative.rs` (new, about 330 lines with tests): the names (`STRIP_MAIN/DEPTH_1/DEPTH_2`,
  `SNAP_SACRIFICE_SLOT`, `SNAP_SACRIFICE_CONFIRM`, `SNAP_INFINITES_FILTER`, `SNAP_INFINITES_SEARCH`,
  `SNAP_INFINITES_SEARCH_CANCEL`, `SNAP_DYNAMIC_ITEM_SLOT`), `RESEARCH_POINT` (15000), `FIRST_ID` (10000), `PowersMenuInput`,
  `PowersMenuOut`, `setup_powers_menu`.
- `rust/crates/trs_input/src/gamepad_helper.rs`: `link_vertical_strips` takes the offset as `i32` (C# `int`; a negative offset
  is no panic when the loop is empty, and a negative index panics as C# throws). The only change to 9c7a code; its two
  test calls are unchanged in meaning.
- `rust/crates/trs_input/src/lib.rs`: the two module lines.

**Interface (what the caller supplies and applies)**
- All functions take `&mut dyn PointStore` (the navigator's `Points`, page 1004 for 3000+, page 1005 for 10000+ and 15000) and
  a `PointCtx`. Snap points are `ElementPoint` lists (the caller maps `trs_ui`'s `get_snap_points` one to one), in tree order.
- `setup_list_screen(store, ctx, ListScreen::{Characters|Worlds}, &ListScreenInput { snap_points, back_center, new_center,
  container_clip, count })`: `back_center`/`new_center` are the panels' inner rectangle centres (integer `Rectangle` centre,
  as the C# `ToRectangle().Center`); `count` is `_playerList.Count` or `_worldList.Count`. Out: `back_button_command` (1 or 2:
  the caller writes `Shortcuts.BackButtonCommand`), `fancyui_highest_index` (`Some` only when a grid point was made: the caller
  writes `Shortcuts.FANCYUI_HIGHEST_INDEX`), `ids`, `change_point` (apply `ChangePoint` after the call).
- `setup_world_creation(store, ctx, &WorldCreateInput { snap_points })`: out `back_button_command` (7), `ids`. No `ChangePoint`.
- `setup_advanced(store, ctx, &AdvancedInput { back, seed_plate, random, options })` and `setup_secret_seeds(store, ctx, back,
  worlds)`: out `back_button_command` (7), `ids`, `change_point` (the closest point of 3000..current, when outside the range).
  The grid is 6 per line for the advanced options and 1 for the secret seeds.
- `world_load_activate(store, ctx)` (returns the `ChangePoint(3000)` target, unlinks 3000) and `update_gamepad_squiggle(store,
  ctx, time, (screen_w, screen_h))`: `time` is `Main.GlobalTimeWrappedHourly` (the caller calls it at the end of the draw, as
  `UIWorldLoad.DrawSelf` does).
- `setup_powers_menu(store, ctx, &PowersMenuInput { snap_points, items_per_line, is_showing_research_menu, search_move_hack })`:
  out `change_point` (the search move wins when the hack is set, as the later C# call), `clear_search_move_hack` (the caller
  clears `Main.CreativeMenu.GamepadMoveToSearchButtonHack` when true).
- Client-kept structs: none new. The lists are the caller's values; the functions write only the link points.

**Accessors the trs_ui screens must expose for the caller (10a; none added here)**
- `CharSelectScreen` (`character_select.rs`): `back` and `new` (panel nodes, private), `container` (the clip, private), the
  player count (`players`, pub). The snap points are not registered (decision 127): the caller must register `Play`,
  `Favorite`, `Cloud`, `Rename`, `Delete` per player id. `tree` and `item_count` are pub.
- `WorldSelectScreen` (`world_select.rs`): `back`, `new`, `container` (private), `worlds` (pub; `item_count()` pub). Snap names
  `Play`, `Favorite`, `Cloud`, `Seed`, `Rename`, `Delete` per world are not registered.
- `WorldCreationScreen` (`world_creation.rs`): `nodes` is pub with `back`, `create`, `random_name`, `name_plate`, `seed_plate`,
  `advanced_seed`. The snap names `Back`, `Create`, `RandomizeName`, `Name`, `RandomizeSeed`, `Seed` and the groups `size`,
  `difficulty`, `evil` are not registered, and the option buttons of `add_options` are not kept in `WorldCreationNodes`: a
  `pub` list of their node ids is needed.
- `AdvancedScreen` (`world_creation_advanced.rs`): `nodes` is pub with `back` (the Apply button, `_backButton`), `seed_plate`,
  `random_button`, `list` and `seed_buttons` (the option grid, 6 per line). `secret_seed_button()` is pub. Snaps not registered.
- `SecretSeedsListScreen` (`secret_seeds_list.rs`): `nodes` is pub with `back` and `buttons` (one per seed, in list order).
  `list_order()` is pub. Snaps not registered.
- `WorldLoadScreen` (`world_load.rs`): no point, no squiggle (the `GlobalTimeWrappedHourly` and screen size come from the caller).
- Creative: the powers menu's strips and the search, cancel and confirm points are not in `trs_ui` (decision 127): the names are
  in `pages_creative.rs`. The four infinite-display registrations (`SetSearchSnapPoint` 176, `SetSearchCancelSnapPoint` 177,
  `SetSnapPoint` 254 and 282) are the trs_ui tree's and are not built.

**Tests** (`timeout 100 cargo test --release --lib -p trs_input`: 691 passed, 0 failed, 4 ignored; 668 before, +23 new)
- pages_world_screens (15): character list for two players, every point's four links, hand-derived from the C# column loop
  (Down to the next row, the last row's Down is the back button, Left to the previous column, the back's Up is the last
  column-0 point, 3002..3011); the empty character list (`ChangePoint(3001)` only past 3001); the world list with the Seed
  column (one row, 3002..3007, back command 2); snaps outside the clip are dropped (the ids shift); an id outside the list throws;
  world creation for groups 3, 2, 2 (every point's links hand-derived: a two or three line has interior links only, and
  `EstablishUpDown` uses the shorter side's last entry); world creation with an empty evil group panics; advanced creation with
  seven options in two rows (the random and seed pairs, the back's Up 3009); the advanced closest-point move (3003 of 3000..3005);
  a missing back button still uses 3000; the secret seeds list (one column; the back's Up is the last seed); the empty secret
  seeds list panics; the world load activation only with the gamepad; the squiggle offsets at t = 0, 0.125, 0.25; the squiggle
  point at the centre plus the offset and at UI scale 2.
- pages_creative (8): the three strips with the offsets and the research-free single (every link hand-derived); the search,
  cancel, confirm and the filter strip (ids 10007-10011 in snap order); the dynamic grid of five in two per line (10012-10016);
  the grid scroll keeps a cell in place and moves nothing before the grid; the search move (`ChangePoint(10008)` and the flag
  cleared); the research button takes strip 0's Right only while shown; the research point must exist; the names.
- gamepad_helper: unchanged tests (the offset is an `i32` literal in the two calls).

**Build:** `cargo build --release --workspace` (from `rust/`): finished, no error. `trs_input` builds with no warning. (A
transient failure in `trs_ui` during this sub-step came from another agent's uncommitted 9c4d work and is gone by the rebuild;
`trs_ui` is not touched here.)

**Not run**
- No T3 probe for these screens: the C# `UiLinkProbe` builds fixture screens through `Main` and does not construct these
  screens (the same reason as 9c7a). The probe runs are owed at the final probe pass (as 9c4c-9c7a). The Rust fixtures are the
  check for now.
- No C# build (no C# changed), no oracle, no sweep, no play test.

**Gaps and open questions**
1. Vanilla crash paths are kept as panics, as in 9c7a's open items: an empty secret seeds list (`array[0, -1]`), an empty
   world-creation group (`array3[^1]`, `array[0]`), a list id outside the list (`array[item.Id, column]`), the creative grid's
   `array[0]` with no strip 0, a missing point (`KeyNotFoundException`, including 15000), and a grid-scroll `Up` of -1
   (`Points[-1]`). The question for the close-out is the same: panic (vanilla) or no-op (a vanilla difference). The secret seeds
   case is the most likely to be reached in play (an empty list): decide with the 10a caller.
2. The snap registrations of all these screens are not in `trs_ui` (decision 127). The points here are correct only once the
   registrations exist (10a).
3. `PointStore::write_position` must be immediate (9c7a gap 1): the setup functions read the point they just wrote
   (`closest_point_of_ids`). Still open for 10a.
4. `ChangePoint` inside the creative setup: only the last one is returned (the search move wins over the keep-in-range move).
   Nothing in between reads `CurrentPoint`, so this matches; recorded here in case a later caller reads it.
5. The `if (true)` else branch of `UIWorldCreation` is dead code in C# and not ported.
6. The C# `List.Sort` of the groups (unstable) vs the port's stable sort: the IDs of one group are distinct, no difference expected.
7. Squiggle float order: `Main.GlobalTimeWrappedHourly * (MathF.PI * 2f)` then `* 2f` for the sine, each trig call in double and
   cast to float, as C#. Checked by the hand values in the tests, not against a dump.

**Vanilla differences:** none intended.

**Handoff to 10a (screens and the navigator's immediate write)**
- Map each screen's snap points to `ElementPoint` in tree order and call the functions above; apply `back_button_command`,
  `fancyui_highest_index` and `change_point` after each call; clear the search hack flag.
- First items for 10a: the immediate `write_position` on `UiLinkNavigator` (gap 3); the `pub` accessors above (the option button
  node ids of world creation and the private panel and container nodes of the character and world lists); the snap
  registrations (decision 127) for these screens and the creative menu.
- The probe pass (T3 dumps for these screens) is owed with the final probe pass.

## 9c4d-BCDE status (2026-12-17)

Code commit 925cc80 (explicit paths: `rust/crates/trs_ui/src/inventory_icons.rs` new, 1,296 lines with 24 tests, and one `pub mod`
line in `rust/crates/trs_ui/src/lib.rs`). This status: a second commit. Parts B, C, D and E of 9c4d are done in one file
(under the 1,500-line split limit, so no `inventory_icons_b.rs`). Part A (`loadout_buttons.rs`) is unchanged. Parts F-H were
committed by other agents (42ade3f, e06337a); this status does not cover them.

No vanilla change, no snapshot, no input bit, no CALL op, no command kind, no dependency. `pristine/` not edited, no C# touched
(no build scripts run), `trs_input` and `trs_client` not touched. Nothing probed or compared with vanilla.

**The parts (C# is `pristine/Terraria/Main.cs` unless noted)**

| Part | C# (lines) | Rust fn | Link points | Input / out / client state |
|---|---|---|---|---|
| B. page icons | `DrawPageIcons` 43689-43755 (called Main.cs 42041) | `draw_page_icons` | 305 (page 2), 306 (page 1), 307 (page 3, capture) | `PageIconsInput` / `PageIconsOut`; no client struct (see below) |
| C. emote bubbles button, page 0 | `DrawEmoteBubblesButton` 43271-43324 (41901) | `draw_emote_bubbles_button` | 309 | `MenuButtonInput` / `MenuButtonOut`, `MenuButtonsState` (`emoteMouseOver`) |
| C. bestiary icon, page 0 | `DrawBestiaryIcon` 43325-43373 (41900) | `draw_bestiary_icon` | 310 | same input/out; `MenuButtonsState` (`bestiaryMouseOver`) |
| D. defense counter, page 16 | `DrawDefenseCounter` 43002-43075 (42312) | `draw_defense_counter` | 1557 | `DefenseCounterInput` / `DefenseCounterOut`; no client state |
| E. PvP and team icons, page 16 | `DrawPVPIcons` 43556-43687 (41890, first in `DrawInventory`) | `draw_pvp_icons` | 1550, 1551-1556 | `PvpIconsInput` / `PvpIconsOut`, `PvpIconsState` (`teamCooldown`, `hidePVPAndTeamIcons`) |

Each function takes `(batch, assets, [state,] input)` and returns `Result<Out, UiError>`. Link points are `LinkPointOut`
(unscaled argument position; the caller converts with `link_points_to_navigator`).

**What each draw does (vanilla order kept)**
- B: three page buttons from `screenWidth - 162 + 82`, stepping 48 left; sheets `DisplaySlots_N` (2/3 for page 2, 4/5 page 1,
  8/10 page 3; highlights 6, 7, 9 at scale 0.9 with origin 2 for 6 and 7). The hit test is `CheckAABBvAABBCollision` with a 1 x 1
  mouse box. The carried-item rules (`mouseItem.stack`, `dye`) are kept. The page click toggles `EquipPageSelected` (an out value).
- C: rectangle 30 x 30 at x 534 (emote) or 498 (bestiary), y 278; `+168` y, `+5` x and scale 0.755 with a chest or shop;
  `+24` y with `editChest`. Frame 1 while hovered (2 px smaller, origin half the size). Clicks are outs; the shared body is `draw_menu_button`.
- D: centre `(inventoryX - 10 - 47 - 47 - 14, inventoryY + InventoryBack.Height / 2)`; the ring colour by difficulty (Expert
  disco, Master and Legendary sine colours, the Legendary lerp), times the 3-second pulse remapped to 0.4..1; number with the
  shadow (spread 2); the hover name is `hoverItemName`, not a mouse text.
- E: the PvP icon at the column `screenWidth - 217` (+46 on page 2), row `179 + mH`; the team grid 60 lower, 10 left, two columns of
  20 px. The hit box of icon `i >= 1` is 12 px wide (vanilla sets `r.Width` after each test; kept, with a test). The PvP and team
  clicks are outs; `teamCooldown` is client state and is set inside the draw (so a later icon in the same draw sees it).

**Call order for the 10a caller (`DrawInventory`)**
1. `draw_pvp_icons` (Main.cs 41890). Apply `inventory_scale` (0.6, or unchanged when hidden).
2. `draw_bestiary_icon`, then `draw_emote_bubbles_button` (41900-41901). Each returns the scale (0.85 or 0.755).
3. Per out, in this order: `click_sound` (sound 12), `tick_sound` (sound 12), `hover_text` (`MouseText` or `MouseTextNoOverride`,
   only when no earlier mouse text), `open` (`IngameFancyUI.OpenUIState`; bestiary also `OnOpenPage`), `clear_talk_npc`
   (`SetTalkNPC(-1)`, `npcChatCornerItem = 0`, `npcChatText = ""`), `consume_mouse_left_release` (`mouseLeftRelease = false`,
   which later draws of the frame read, so apply it before them), `mouse_interface`, link points.
4. Later, at 42041: `draw_page_icons` with `mouse_item_equip_page` = the EquipPage that `ItemSlot.SelectEquipPage(mouseItem)` leaves
   (-1 for none; the slot part computes it). Apply `equip_page_selected`, `equip_page`, `play_sound_10`, `open_capture` (CaptureManager
   Active), `block_mouse`, `quick_screenshot`, `hovered` (the caller's `num22`), and the three link points.
5. At 42312 (the `DrawDefenseCounter` call site): `draw_defense_counter` with `inventory_scale` as set by step 2 (0.85).
6. PvP outs (step 1): `toggle_hostile` (`player.hostile = !hostile`, then `NetMessage.SendData(30)`), `team_change` (`player.team = i`,
   then `SendData(157)` in a session or `Spawn(TeamSwap)` with team spawns), `team_change_refused` (`NewText`, server message colour),
   `click_sound`, `hover_text` (`MouseTextHackZoom`, no override), and the link points.
7. Client state to keep across frames: `MenuButtonsState`, `PvpIconsState`. `EquipPage` and `EquipPageSelected` stay with the caller
   (the page draw returns both new values).

**Textures (fixture sizes; the real sheets are not in this checkout)**
`Images/Extra_58` 48 x 32 (3 x 2 frames), `Images/Inventory_Back` 52 x 52, `Images/UI/Emotes` and `Images/UI/Bestiary` 60 x 30 (2 x 1),
`Images/UI/PVP_0` 28 x 70 (2 x 7), `Images/UI/PVP_1` 84 x 14 (6 across), `Images/UI/PVP_2` 16 x 16, `Images/UI/DisplaySlots_0` to `_10`
30 x 30. All are in `INVENTORY_ICON_TEXTURES` / `add_inventory_icon_textures`. The positions that depend on the size (the link
points, the hit boxes) are hand-derived from these fixtures and must be re-derived once the real sheets are loaded.

**Tests (`timeout 100 cargo test --release --lib -p trs_ui`)**
- `trs_ui` lib: 1258 passed, 0 failed (24 in `inventory_icons::tests`: page link points at 1.0, 1.5, 2.0; idle sheets; hover and
  highlight; the click toggle and sound 10; the capture button (mouse, gamepad, disabled and red tint); the carried-item rules and
  the page fallback; menu centres with chest and edit offsets; idle and hover frames; the emote hover and click; pending actions and
  the bestiary click; the defense link point and centre; classic, expert, master and legendary colours (hand values:
  (4, 8, 12, 102), (102, 24, 0, 102), (20, 82, 20, 102)); zero defence; the PvP icon position and link; the team links;
  team row only; the PvP click cooldown (alpha 63 when cooling); the team click refused or taken; the team hit-box quirk;
  hidden icons).
- `cargo build --release --workspace` (from `rust/`): exit 0.

**Not run:** probes (the T3 dump of these producers against vanilla's `SetPosition` lines, owed in the final probe pass, as 9c4c),
C# builds (no C# changed), oracle, sweep, play test.

**Gaps and open questions**
1. Real texture sizes (above): the hit boxes and the link positions depend on them. Check once a loaded asset set exists.
2. The defense number's text position uses `MeasureString` of `FontAssets.MouseText`; the tests use an empty font (measure 0), so
   the number's position is not tested, only the textures, colours and link point. Owed with the real font.
3. Float rounding assumed as XNA: `Color * float` truncates each channel (`color_mul`, as `draw.rs`), `Color.Lerp` truncates
   (as `popup_text.rs`). The sine is computed in f32 and passed through f64 `sin` (C# `Math.Sin` on a float); bit equality of the
   colour is not checked against vanilla.
4. `hidePVPAndTeamIcons` is set by `DrawInventory`'s page logic in vanilla (Main.cs 42914-42940, 43560); this part only reads and
   clears it. The caller keeps it in `PvpIconsState`.
5. The PvP team text (the team colours) is the en-US value in the code (keys `UI.TeamIcon*_Active/_Inactive`, `UI.PvpIcon_*`),
   not a localisation lookup; the other strings: `GameUI.Emote`, `GameUI.Bestiary`, `UI.DefenseDamageReduction`, `LegacyInterface.10`
   ("Defense"), `LegacyMisc.84` ("You can't change teams inside your team's blocks!"), `UI.Expert/Master/Legendary`. Same as the
   loadout part: the localised lookup belongs to the caller (10a).
6. `TeamChangeAllowed()` is an input (`Player.cs` 4503 returns true today).
7. Mouse text: `MouseText` and `MouseTextHackZoom` with the default hacked values do the same thing in vanilla (Main.cs 20330-20333),
   so both are `HoverText` with `no_override` false; `MouseTextNoOverride` is `no_override` true.

**Vanilla differences:** none intended.

**Handoff**
- Parts B-E of 9c4d are done and tested. The caller steps for 10a are in "Call order for the 10a caller" above.
- Next: the 9c4d table's remaining rows (F, G, H) are already committed by other agents (42ade3f, e06337a, see their status sections).

## Sort button fix status (2026-12-17)

**Scope.** Vanilla `Main.DrawInventory` sort button (`pristine/Terraria/Main.cs` 42770-42796): the click (`mouseLeft && mouseLeftRelease` on the hovered button) does `mouseLeftRelease = false`, `ItemSorting.SortInventory()`, `PlaySound(12)`. The trs_ui draw (`inventory_sort_button`, link point 302 from 9c4c) had no click output, so the release clear was missing from the UI side.

**Code (commit b9b0af4).**
- `rust/crates/trs_ui/src/inworld.rs`: `InventorySortInput` gains `mouse_left`, `mouse_left_release`. `InventorySortOut` gains `sort_request`, `consume_mouse_left_release`, `play_sort_sound`. They are set inside the hover branch, before the hover tick and the hover text (the same place as vanilla's click). Nothing else changed.
- `rust/crates/trs_client/src/click_router.rs`: `route_inventory_sort` no longer decides the release itself; it consumes the clock when `out.consume_mouse_left_release` is set. The record push is unchanged (kind 9, pending flag set when the lock holds, and that push still happens with pending actions, as before).

**Tests.** trs_ui: `a_click_with_the_release_requests_the_sort_clears_the_release_and_plays_sound_12`, `a_click_without_the_release_edge_requests_nothing`, `a_click_with_pending_actions_or_outside_the_box_requests_nothing`, `hover_only_does_not_clear_the_release`. trs_client: the existing sort-button tests now build the out with the draw's click flags.
- `cargo build --release --workspace`: exit 0, 0 errors.
- `cargo test --release --lib -p trs_ui`: 1262 passed, 0 failed.
- `cargo test --release --lib -p trs_client`: 158 passed, 0 failed.

**Not run.** No probes, no oracle, no hash checks. No cross-crate test that feeds the same inputs to both the draw and the router (the router is not yet called from a live path, see below).

**Caller order to keep when wiring.** Vanilla order at the click: `mouseLeftRelease = false`, then `SortInventory()`, then `PlaySound(12)`, then `DoStatefulTickSound` (the hover tick), then the draw, then the hover text. The caller must pass the release clock (`ClickClocks::mouse_left_release`) as `mouse_left_release` and apply the consume to that same clock.

**Open points.**
- `route_inventory_sort` is not called from any live path yet (only its own tests); the caller wiring is part of the 9c8/10a call order, not this fix.
- `sort_request` is not used by the router: the router pushes kind 9 on its own edge test, so the two must agree on the same inputs when wired. A check should compare them then.
- No vanilla differences added.

**Handoff.** When the sort button's caller is wired, pass the release clock into `InventorySortInput` and apply `consume_mouse_left_release` to it. The router then becomes a thin consumer of the same value.

## 9c8a status (2026-12-17)

Code commit 7b63b7b (explicit paths). This status: a second commit. Scope as the split row 9c8a: `UIManageControls.cs`
961-1098 (`SetupGamepadPoints`, `ForceMoveTo`), the eight slider gamepad `Func`s (the ids 1000-1008 except 1006), and
`UIBestiaryTest.cs` 525-860 (`SetupGamepadPoints`, `MoveToVisuallyClosestPoint`, `TryMovingPages` 856).

**Where the slider Funcs are (answer to the brief's question).** They are NOT in `UILinksInitializer.Load` (cs 105 on).
They are the `setStatusGamepad` lambdas of the `CreatePanel` cases `sp3`-`sp8`, `sp18`, `sp19` in `UIManageControls.cs`
(457-650), passed as the 4th argument of `UIKeybindingSliderItem` with `sliderIDInPage` 1000-1005, 1007, 1008 (no 1006).
`UIKeybindingSliderItem.cs` 105-108 runs the `Func` while the row is hovered and `AllowEditing` is set.

No vanilla change, no snapshot, no input bit, no CALL op, no command kind, no dependency (std and `terraria_rs` only).
`pristine/` not edited. No C# built or run (none changed). `trs_ui` not touched. No probe written (the brief's checks are the
fixtures). `timeout 100 cargo test --release --lib -p trs_input`: 720 passed, 0 failed, 4 ignored (29 new: 17 controls, 12
bestiary). `cargo build --release --workspace`: finished, no error.

**Files**
- `rust/crates/trs_input/src/pages_controls.rs` (new): `ManageSlider` (the eight rows; `id`, `from_id`),
  `get_lerp_value_clamped` (Utils.cs 315-345), `slider_gamepad_action(slider, profile, inv_move_option_cd, stick_x)`,
  `ControlsButtons`, `ControlsLayoutIn`, `ControlsLayoutOut`, `ControlsPageState { force_move_to }` with `apply_effect`
  (takes `InputEffect::ForceMoveTo`), `setup_gamepad_points(store, ctx, input, state)`.
- `rust/crates/trs_input/src/pages_bestiary.rs` (new): `BestiaryGrids { filter, sort, entry }` (`Some((w, h))` when the grid is
  open), `BestiaryLayoutIn`, `BestiaryLayoutOut`, `setup_gamepad_points(store, ctx, input)`, `try_moving_pages_offset`.
- `rust/crates/trs_input/src/lib.rs`: two module lines.

**Layout rules (what the tests check, with C# cites in the comments)**
- Controls: buttons 3000 back, 3001 keyboard, 3002 gamepad, 3003 profile, 3004 vs1, 3005 vs2, 3006 style (cs 965-971), all
  linked to 3007 below. Back button command 4. The list's snaps are culled to the clip (`CullPointsOutOfElementArea` code,
  both edges inclusive) and sorted by `Id`. The `Thin` branch takes two snaps (its own `num3++` runs before the second point is
  linked, cs 1002-1055); `Wide` and other names take one (cs 1057-1090). `Points[3000].Up` follows the last point written.
  `ForceMoveTo` is clamped `[3000, FANCYUI_HIGHEST_INDEX]` (C# `MathHelper.Clamp` order) and cleared on use.
- Bestiary: named points 3000 BackPage, 3001 NextPage, 3002 ExitButton, 3003 FilterButton, 3004 SortButton, 3005
  SearchButton, 3006 SearchCancelButton (cs 571-577); the last snap of a name wins. Back command 1. The grid points start at 3007
  and the first open grid in the C# chain (filter, then sort, then entry) is the only one set up (cs 592, 643, 670).
- Hand-derived fixtures (in the test comments): controls `[Wide, Wide, Thin]` and `[Thin, Thin, Wide, Thin]` with exact
  up/down/left/right values; bestiary without a grid (fixed row only), entry 2x2 with 3 entries, filter 2x2 with 3 entries, sort
  1x2 with 2 entries, the first-open-grid rule, the closest move (3001 for mouse (21,10)), and the no-move cases.
- Sliders, derived from cs 457-650: `sp3` `TriggersDeadzone` (dead zone `InterfaceDeadzoneX`, sens 0.35, range 0..0.95); `sp4`
  `InterfaceDeadzoneX` (dead zone 0.35, sens 0.35 literal); `sp5`-`sp8` thumbstick deadzones (as sp3); `sp18`
  `HotbarRadialHoldTimeRequired` (-1 is 1.0, 301 steps, `(int)` truncation, 301 maps to -1, sens 0.5); `sp19`
  `InventoryMoveCD` (4 to 12, cooldown 8 on a move, decrement while > 0, sens 0.5). Each row checked over the 20 stick values
  against an independent restatement of the rule; the hotbar row gives 298 for a full stick left from -1, and the inventory row
  moves by one or none.

**Rebinding lock (9d1 link).** The lock and the memo of the last point are `InputState` fields (`navigator_rebinding_lock`,
`memo_of_last_point`, `can_release_rebinding_lock`; rebinding.rs and input_update.rs). The release emits
`InputEffect::ForceMoveTo(memo)` (input_update.rs 124-131, PlayerInput.cs 885-895). This screen reads NO listening flags:
UIManageControls.cs has no `ListenFor` or `NavigatorRebindingLock` read. The screen's only share is `ForceMoveTo`, taken by
`ControlsPageState::apply_effect`. The listening flags are not duplicated here.

**What `trs_ui` must expose (10a caller; not added here)**
- Controls (`controls_screen.rs`, the struct fields are `pub(crate)`): an accessor for `uilist`'s `get_snap_points` (the "Wide"
  and "Thin" points are already set by `place`, cs 654-672) and its clipping rectangle (`list::clipping_rectangle`); the centres
  of the seven buttons (`button_back`, `button_keyboard`, `button_gamepad`, `button_profile`, `button_vs1`, `button_vs2`,
  `button_style`, each `GetInnerDimensions().Center`). The slider rows' gamepad action is NOT ported in trs_ui: the caller calls
  `slider_gamepad_action` for the row whose `slider_id` (controls_items.rs 340) is hovered (`UIKeybindingSliderItem` 105-108).
  The `UIKeybindingSliderItem` gamepad hook is still to be wired (9c8b or 10a).
- Bestiary (`bestiary_screen.rs`): the snap points are NOT all set. trs_ui sets "Entries", "Filters" and "SortSteps" only.
  Missing: "BackPage", "NextPage", "FilterButton", "SortButton", "ExitButton", "SearchButton" and "SearchCancelButton"
  (UIBestiaryTest.cs 228, 237, 270, 290, 381, 111-112). Also the open flags and grid sizes of the three grids: `filter` is
  `Some(entries_to_show-like (perRow, howManyRows))` from the filter grid, `sort` is `(1, button count)`, `entry` is
  `bestiary_grid::entries_to_show(w, h)` (the `GetEntriesToShow` of UIBestiaryEntryGrid.cs 79-86). `TryMovingPages` is
  `GridState::offset_by_pages(direction, max)` (bestiary_grid.rs 112) with `max` the entry grid's count: the trs_input
  `try_moving_pages_offset` gives the same offset.

**Not run**
- No T3 probe (the brief's fixtures are the check). The probe for these two screens is owed with the page probe pass (as 9c4c-9c8a).
- No C# build, no oracle, no sweep, no play test.

**Gaps and open questions**
1. `PointStore::write_position` must be immediate (as 9c7a gap 1); 10a's caller needs it on `UiLinkNavigator`.
2. The bestiary's grid build with an open one-row filter grid reads `gridPoints[w, -1]` in C# (IndexOutOfRange) and panics here,
   the same. A zero-size grid also panics (C# `[0, 0]`). Kept as vanilla crashes, as 9c7a gap 4; the choice "don't crash" for
   the lock-on case (9f1 answer 3) applies here too, asked at the close-out.
3. A missing named snap point (e.g. no "SortButton") is a C# NullReferenceException; a panic here (kept).
4. `GoBackFromVirtualKeyboard` (cs 306-309, `ChangePoint(searchButtonLink.ID)`) is not ported: the virtual keyboard is out of 1.0.
   The search point 3005 is returned in `BestiaryLayoutOut.search_button_link` for it.
5. The C# `List.Sort` is unstable; the port's is stable (as 9c7a gap 5); the snap ids are distinct within a name here too.
6. `GetLerpValue` is a local copy (`get_lerp_value_clamped`): `terraria_rs`'s copy is private to its npc modules.

**Vanilla differences:** none intended.

**Handoff to 9c8b (UIEmotesMenu 330-658, UIAchievementsMenu 197-223)**
- Reuse `gamepad_helper` (`make_link_point`, `ordered_points_by_category`, `pair_*`, `closest_point_of_ids`, `PointStore`), the
  `get_and_set`-style unlink-then-place order, and the `BGrid` shape of `pages_bestiary.rs` (signed indices, panic on out of range).
- The emotes and achievements screens take their element positions as `ElementPoint` lists (the caller maps `trs_ui`'s snap
  points), as here.
- Items for 10a's caller: the immediate `write_position`, the controls and bestiary accessors above, and the bestiary's seven
  missing snap names.

## 9c8b status (2026-12-17)

Code commit 664edc6 (explicit paths: `pages_emotes.rs` new, `pages_achievements.rs` new, `lib.rs` two module lines). This status:
a second commit. Scope as the split row 9c8b: `UIEmotesMenu.cs` 330-658 (`SetupGamepadPoints2` 330-506, the live one called from
`Draw` at cs 327; `SetupGamepadPoints` 508-643, which nothing calls; `GetEmoteGroup` 646-651) and `UIAchievementsMenu.cs` 197-223
(`SetupGamepadPoints`, called from `Draw` at cs 136; `OnActivate` cs 177-196 for the `ChangePoint(3002)`). No vanilla change, no
snapshot, no input bit, no CALL op, no command kind, no dependency (std and `terraria_rs` only; `trs_input` helpers only).
`pristine/` not edited. No C# built or run (none changed). `trs_ui` not touched. No FNA read (not needed).

**Files**
- `rust/crates/trs_input/src/pages_emotes.rs` (new): `get_emote_group`, `setup_gamepad_points` (live), `setup_gamepad_points_legacy`
  (dead in vanilla, ported as written), `EmotesLayoutIn { snap_points, back_center, container_clip }`, `EmotesLayoutOut { back_button_command, ids }`,
  constants `BACK_BUTTON_COMMAND` (1), `BACK_POINT` (3001), `GROUP_COUNT` (7), `PER_ROW` (14). The private `EmoteGrid::get` is `TryGetPointOnGrid`.
- `rust/crates/trs_input/src/pages_achievements.rs` (new): `setup_gamepad_points`, `on_activate_change_point(using_gamepad_ui)`,
  `AchievementsLayoutIn { back_center, outer_center, category_centers }`, `AchievementsLayoutOut { back_button_command, fancyui_highest_index }`,
  constants `BACK_BUTTON_COMMAND` (3), `BACK_POINT` (3000), `OUTER_POINT` (3001), `ON_ACTIVATE_POINT` (3002).
- `rust/crates/trs_input/src/lib.rs`: the two module lines.

**Tests** (`timeout 100 cargo test --release --lib -p trs_input`: 732 passed, 0 failed, 4 ignored; 720 before, +12 new).
- Emotes (8): `get_emote_group` sort and name filter; three groups (3, empty, 15, 1) with the partial rows and the wrap: IDs 3002-3020
  row-major, the back point's Up 3020, and the links of 10 points, hand-derived from cs 398-505 (grid row 0 = group 0, rows 1-2 = group 2,
  row 3 = group 3); a full row of 14 (both ends wrap); 15 in one group (second row, Up to 3002, Down of 3002 is 3016); an empty menu
  (only 3001 changed); a snap outside the clip is dropped before grouping (IDs stop at 3003); the `UIScale` on the positions;
  the legacy function on one group of three (Up -1, Down 3001, the wraps, back Up 3002).
- Achievements (4): four categories at `UIScale` 2 (every link of 3000-3005 checked, positions doubled, highest index 3005); no
  categories (no `FANCYUI_HIGHEST_INDEX` write, back Up 3002); one category (both ends -3 and -4); `OnActivate` with and without the gamepad UI.
- All checks are against hand-derived values in the test bodies (cite comments per point); none uses an oracle.

**Build:** `cargo build --release --workspace` (from `rust/`): finished, no error.

**Not run**
- No probe, no T3 link capture, no oracle, no sweep, no play test (as the brief). The page probe for these two screens is owed with the
  final probe pass (as 9c4c-9c8a).
- No C# build (no C# changed).

**Gaps and open questions**
1. `PointStore::write_position` must be immediate (as 9c7a gap 1 and 9c8a gap 1); 10a's navigator needs it.
2. Emote quirk kept: the live function ends with `Points[3001].Up = up`, where `up` starts at 0. An empty menu (no `Group` snap
   left after the clip cut) therefore leaves `Points[3001].Up == 0` (not the 3002 written at the start). Vanilla behaviour; if the
   navigator treats point 0 as a real point, the back point can jump there. Confirm at the probe pass.
3. The legacy `SetupGamepadPoints` (UIEmotesMenu.cs 508-643) is dead in vanilla: only its port exists, tested on a single group.
   Multi-group behaviour of the legacy function is not tested (its `Up` loop reads earlier groups' lengths).
4. The achievements list items have no gamepad points in cs 197-223 and the screen has no snap points; the list's scroll is not part of
   this layout (the brief's "achievements list with scroll" has no counterpart in these lines). If the list points live in another
   C# range, they are not in this sub-step.
5. Panic paths kept as vanilla crashes: `set_position` and `pt_mut` on an absent key (`Points[id]`, KeyNotFoundException); `groups[num11]`
   is guarded as in C# (`num11 > 0`), so no new panic there; `snaps` with the `Group g` name and an absent point 3001 is a crash in C#.
6. The C# `List.Sort` (`GetEmoteGroup`) is unstable; the port's stable sort gives the same order because the IDs in a group are distinct
   (the item index, `EmotesGroupListItem.cs` 86).
7. The `Back` snap of the emote panel (`UIEmotesMenu.cs` 87) is not used by the layout (the layout takes `_backPanel`'s centre, cs 338).

**What trs_ui must expose (10a caller; not added here)**
- Emotes (`UIEmotesMenu` screen): `GetSnapPoints()` in tree order, with the `Group g` snaps (name `"Group " + group index`, id = the emote
  index in its item, `EmotesGroupListItem.cs` 86) mapped to `ElementPoint`; the back panel's inner-rectangle centre (integer `Rectangle` centre);
  `_container`'s clipping rectangle (`list::clipping_rectangle`-style, device pixels). The scroll bar is not part of the layout.
- Achievements: the back panel's inner centre, `_outerContainer`'s inner centre, and the four `_categoryButtons` inner centres (as f32).
  `OnActivate` calls `on_activate_change_point(PlayerInput.UsingGamepadUI)` and `ChangePoint(3002)` if it returns `Some`. The caller
  writes `Shortcuts.BackButtonCommand` and `FANCYUI_HIGHEST_INDEX` (the `Option`).

**Vanilla differences:** none intended.

**Handoff**
- 9c8b closes the gamepad pages (9c4a-9c8b). The remaining sub-step of plan 71 is 9f2 (close-out), then 10a (caller wiring).
- For 10a: the immediate `write_position`, the screen accessors (9c7a, 9c8a), the bestiary's seven missing snap names (9c8a), the
  emote and achievement centres above, and the slider `slider_gamepad_action` hook (9c8a).
- The `UIKeybindingSliderItem` gamepad hook (9c8a) is still not wired; it belongs to 10a (the controls screen caller).

## 9f2 status (2026-12-17)

Code commit 232b3f9 (`Plan 71 9f2: mod registry ... profile save at the settings save point`, explicit paths). This status:
a second commit (with `tools/PLAYTEST_9.md`). Compile-only: `cargo build --release --workspace` finished; no probe, oracle,
sweep or game run in this sub-step; no C# or rewriter change (no C# build needed). No snapshot change, no input bit, no CALL
op, no command kind, no dependency.

**Files**
- `rust/crates/trs_input/src/mod_registry.rs` (new): the mod hooks (below), with 7 tests.
- `rust/crates/trs_input/src/key_config.rs`: `KeyConfiguration.unknown` (kept binding entries), `add_known_trigger`, and
  `read_preferences` keeps unknown names instead of dropping them (the old test is renamed and asserts the kept entry);
  `write_preferences` writes the kept entries last. 1 new test.
- `rust/crates/trs_input/src/controls_glue.rs`: `flush_profile_changes` is replaced by `mark_profile_dirty` (no write) and
  `save_settings(profiles, state, config_saved)` (the settings save point). `apply_controls_outs` no longer writes.
  Tests updated (the fixture's `apply` no longer returns a bool; `save()` is the save point) and 1 new test.
- `rust/crates/trs_input/src/lib.rs`: one `pub mod mod_registry;` line.
- `tools/PLAYTEST_9.md` (new): the user's play, visual and listening checklist for step 9, NOT RUN.

**Mod hooks (plan 71, Mod-readiness rules 1 and 4)**
- Triggers: `ModRegistry::add_trigger(name, defaults)`. A mod trigger name must be `<namespace>:<name>` (both parts
  non-empty, one colon), so it can never equal a vanilla name; a duplicate or a vanilla name is an error; defaults name only
  the four stored modes (`Mouse` has no key configuration; an error). A rejected trigger changes nothing.
  `extend_set` adds the mod names (false) after the 60 vanilla names of a `TriggersSet`; `extend_profile` and
  `extend_profiles` add them to the four key configurations of each profile and of each preset (`OriginalProfiles`).
  `compare_diffs` and `TriggersSet::reset` iterate `key_status`, so a mod trigger gets its JustPressed and JustReleased too.
- Bindings by name: a binding is `name -> list of key names` in the mode's key configuration. A binding the file holds for
  a trigger that is not known yet is kept in `KeyConfiguration.unknown` and moved into `key_status` when the trigger is added
  (`add_known_trigger`); with no file entry the default is used. Written back after the vanilla entries, so a file saved
  with the mod loads without it and saves the same bytes (round trip, below).
- Pages: `register_mod_page(nav, page, id, automated_default)` over `UiLinkNavigator::register_page`. Rules: page id at least
  `MOD_PAGE_ID_MIN` = 10,000 and above the vanilla maximum (`vanilla_page_max()` = 1005, `page::ALL`); page not registered
  yet; every point id above the vanilla maximum (`vanilla_point_max()`, from `point::ALL`) and not registered yet. A rejected
  page changes nothing. The point rule is the one addition to the plan's wording: mod point ids must be above the vanilla
  point maximum (22,000), because vanilla point ids run up to there and share the navigator's point table.

**Save timing (9d1 gap 2, the user's answer at the 9f1 checkpoint: "profiles are saved on vanilla's timing")**
- Nothing writes `input profiles.json` except `save_settings`. Controls writes set `state.profile_changed` (through
  `mark_profile_dirty`, or the apply functions); the rebinding capture sets the same flag (rebinding.rs 122).
- `save_settings(profiles, state, config_saved)` mirrors vanilla's `Main.SaveSettings` (Main.cs 4194-4308): when `config.json`
  did not save (`config_saved` false), it returns false and writes nothing, as vanilla does not reach `PlayerInput.Save()`.
  Otherwise it writes the file when a write is pending, and clears the flag only when that write succeeds.
- Difference (new, not yet approved, see the close-out question 3): vanilla writes the profile file at every
  `SaveSettings`; the port writes it only when a profile write is pending. The bytes are the same when the file was not
  edited by hand in between; a hand edit is kept by the port and overwritten by vanilla.

**Tests** (run with the bounded timeout; all pass)
- `timeout 100 cargo test --release --lib -p trs_input`: 741 passed, 0 failed, 4 ignored (732 before 9f2; 9 new).
  - `mod_registry` (7): the name and mode checks; the mod trigger is added after the 60 vanilla names and the vanilla list
    is unchanged (`KNOWN_TRIGGERS` 60); the per-mode binding and the untouched vanilla binding; the profile file round trip
    byte-for-byte with and without the mod (file A is the vanilla file; B is written with the mod; B loads and saves equal
    with the mod, and equal without it because the entry is kept); a mod page registers and the vanilla page and point are
    unchanged; the page id and point id rules; the vanilla maxima.
  - `key_config` (1 new: `add_known_trigger`; the read test renamed and changed to the kept entry).
  - `controls_glue` (1 new: `save_point_writes_only_when_config_saved_and_a_write_is_pending`; the slider and saved-file
    tests now assert that nothing is written before the save point).
- Note: the first run of the round-trip test failed because `InputProfiles::initialize` does not read the file (vanilla's
  `Load` does); the test now calls `load()` after `initialize` in every case. The fixed run is the one counted above.
- `timeout 100 cargo test --release --lib -p trs_client`: 158 passed, 0 failed.
- `timeout 100 cargo test --release --lib -p trs_platform`: 37 passed, 0 failed.
- `timeout 100 cargo test --release --lib -p trs_ui`: 1262 passed, 0 failed (no change in these three crates; run as checks).

**Not run:** every probe and oracle (none was written in 9f2); the live `TRS_INPUT=1` run and `tools/PLAYTEST_9.md` (the user's).

**Gaps**
1. No caller yet: nothing in `trs_client` calls `ModRegistry` (10a wires `extend_profiles` after each profile initialisation,
   `extend_set` on each `TriggersSet` of the pack, and `save_settings` at the nine `SaveSettings` call sites: Main.cs 4363,
   4732, 19980, 42749, 48955, 49600, 49633, 50882, 51200).
2. The loader that hands out mod ids (10,000 and up) is step 14's; until then the ids are a rule, not an allocation.
3. A mod default applies to a profile whose file has no entry for the trigger. A user who clears a mod binding while the mod
   is loaded gets the default back at the next load (vanilla's own rule: an empty list is not written).
4. A mod trigger is a named bool in `key_status` only: it has no sim input word. A mod that needs a sim effect needs a
   command kind (mods use kinds from 256, the 8i registry) and its own sim side.
5. `extend_profiles` must run again after any profile re-initialisation (vanilla's `PlayerInput.Initialize`); it is
   idempotent (`add_known_trigger` does nothing for a known name), so calling it twice is safe.

**Vanilla differences from this sub-step:** (a) profile names not in the table are kept in the file (plan 71 Mod-readiness,
already announced); (b) the profile file is written at the save point only when a write is pending (new: question 3 of the
close-out). No difference from the mod registry itself: with no mod registered, the vanilla file and the trigger list are
unchanged (tests above).

**Open questions:** the close-out's questions 3, 4 and 5 (save-when-pending, the kept names, the id and name conventions).

**Handoff (to 10a):** call `extend_profiles` and `extend_set` after `InputProfiles::initialize` and `TriggersPack::initialize`;
call `save_settings` after the `config.json` write at each `SaveSettings` site; call `mark_profile_dirty` nowhere outside the
glue (the controls outs already do it); mod pages only through `register_mod_page`.

## Step 9 close-out (2026-12-17)

Status of plan 71 at the end of step 9: every sub-step of the split list is built compile-only (9a0a to 9f2, the gamepad pages
9c4a to 9c8b, the follow-ups and the two probe runs). Nothing is played, looked at or heard yet. The live `TRS_INPUT=1` run
and `tools/PLAYTEST_9.md` are the user's (it runs at 10a, when the client has a layer driver). The parity checks run so far
are the two probe runs (A and B) on scratch copies, plus the unit tests. The step 9 gate of VALIDATION_RULES (compile only,
since 2026-12-15) is met: `cargo build --release --workspace` finished at 232b3f9.

### 1. Sub-step status

Counts are `trs_input` lib tests unless the row says otherwise. "Probes run" are the probe runs A and B (scratch copies only,
the user's go on 2026-12-17); the rest are the sub-step's own unit tests.

| Sub-step | Code commit | Tests (passed, 0 failed) | Probes run | Probes not run |
|---|---|---|---|---|
| 9a0a T1 tooling (probe, script format, replay harness) | f7ca364 | 10 (at 9a0a) | T1 in run A | none |
| 9a0b T2 FNA probe, FNA source read (reference only) | babe115 | none (tooling) | T2 in run B | none |
| 9a1 data model (`TriggersSet`, `KeyConfiguration`, generated triggers) | 754b5bf | 38 | none | none |
| 9a2 XNA tables and SDL maps (generated) | 9f0d591 | 49 | reflection cross-check in run B (`gen-input-tables.sh`): match, keymap fixed | none |
| 9a3a JSON store, `PlayerInputProfile` | f9fe589 | 78 | T4 in run B | none |
| 9a3b profiles, presets (generated), `InputProfiles` | 2cfde1a | 104 | T4 in run B: init dump identical (3,372 lines), load and save byte-equal | none |
| 9a4a input state, cursor rules, fast use, building mode | 8ffd6f7 | 145 | T1 in run A | none |
| 9a4b per-tick input update, mouse and keyboard reads | e9a1edd | 168 (+1 ignored) | T1 scripts 1-3 in run A | none |
| 9a5 gamepad input path, dead zones, d-pad snap | c24d7f6 | 193 (+1 ignored) | T1 scripts 4-5 in run A | none |
| 9a6 instruction text, glyph tags | c361364 | 222 (+1 ignored) | none | T1 extension (15 states) |
| 9a7 lock-on, smart select pointer | e7559f3 | 243 (+1 ignored) | none | T1 lock-on extension, 8a draw equality |
| 9a8 selection radials, hotbar controls | 9fcf841 | 279 (+1 ignored) | none | T1 radial and hotbar extension |
| 9b1 SDL3 keyboard, text, clipboard, raw input (`trs_platform`) | 29b993c | trs_platform 17 (at 9b1) | T2 keycode and wheel in run B | the text, clipboard and focus rows of the 9b1 check against FNA (not compared) |
| 9b2 `GetInputText`, window hotkeys | 128af6c | 408 (+1 ignored) | rewriter idempotency in run A (PASS) | `GetInputText` 40-event T1 script |
| 9b3 SDL3 gamepad glue (`trs_platform`) | ddfbea3 | trs_platform 37 | T2 pad rows in run B (trigger probe source fixed) | none beyond run B |
| 9c1a gamepad ids (generated), `UILinkPoint`, `UILinkPage` | cb4601d | 293 (+1 ignored) | none | none (`--check` is the test) |
| 9c1b navigator, `GamepadMainMenuHandler` | 7db65b3 | 307 (+1 ignored) | T3 in run B: 17 ticks identical | T3 for the pages (see 9c4a-9c8b) |
| 9c2 initializer helpers | 413a771 | 337 (+1 ignored) | none (fixture tests) | none |
| 9c3a `ItemSlot` gamepad points and craft helpers | a9c1f97 | 365 (+1 ignored) | none | point dump for 60 slots and every context |
| 9c3b `ItemSlot` gamepad instruction strings | dfa2483 | 396 (+1 ignored) | none | instruction text dump (30 fixtures) |
| 9c4a pages 0-3 (inventory, coins, ammo, armour) | fce3f9b | 474 (+4 ignored) | none | T3 page dump, text dump |
| 9c4a2 instruction texts of pages 0-3 | 2aefa04 | 491 (+4 ignored) | none | text dump |
| 9c4b pages 7, 8, 16-21 | 6d5e896 | 535 (+4 ignored) | none | T3 page dump, text dump |
| 9c4c `LinkPointOut` producers (`trs_ui`) | 6171b3c | trs_ui 1184 | none | producer dump at three UI scales |
| 9c4c2 slot producer, record tests, client conversion | fca0617 | trs_ui 1186 (+6 `inworld2`), trs_client 158 | none | producer dump |
| 9c5 pages chest, shop, reforge, housing, crafting, hair, clothes, banners | 1741a14 | 594 (+4 ignored); trs_ui 1187 | none | T3 page dump, text dump |
| 9c5b crafting, toggles, hair producers (`trs_ui`) | 9e58999 | trs_ui 1195 | none | producer dump |
| 9c6 menu pages 1000-1005, NPC chat producers | d1dc08c | 642 (+4 ignored); trs_ui 1196 | none | T3 page dump, text dump |
| 9c6b options link points, `Shortcuts` writes | 4542038 | trs_ui 1199 | none | T3 dump |
| 9c6c menu tail gamepad lines (point 2000) | 5532c7a | trs_ui 1205 | none | T3 dump |
| 9c7a gamepad helper, character creation | 45d1c47 | 668 (+4 ignored) | none | T3 link order per category |
| 9c7b world and character screens, creative menu | b7f868a | 691 (+4 ignored) | none | T3 link order per screen |
| 9c4d page icons, loadout buttons (`trs_ui`) | c87ef76 | trs_ui 1215 | none | producer dump |
| 9c4d parts B-E (page icons, buttons, defense counter, PvP icons) | 925cc80 | trs_ui 1258 | none | producer dump |
| 9c4d part F (EquipPage 2 buffs) | 5817385 | trs_ui 1234 | none | producer dump |
| 9c4d part G-H (advisor 1570, stack to chests 301) | e06337a | trs_ui 1234 | none | producer dump |
| Sort button click outputs (follow-up) | b9b0af4 | trs_ui 1262, trs_client 158 | none | none |
| 9c8a controls and bestiary points | 7b63b7b | 720 (+4 ignored) | none | T3 dump |
| 9c8b emote menu and achievements points | 664edc6 | 732 (+4 ignored) | none | T3 dump |
| 9d1 rebinding capture and controls writes | 357c72e | 430 (+1 ignored) | T4 (profile file) in run B | scripted rebinding T1 session |
| 9e1 senders kinds 2-10, click router | f41dce8 | trs_client 128 | none | live driver, batteries |
| 9e3 senders kinds 13-22 | 14c3d5e | trs_client 138; trs_ui 1172 | none | live driver |
| 9e2 kinds 11-12 (craft click, quick-craft bit, reforge panel) | 35747ab | trs_client 143; trs_ui 1180; terraria_rs craft 31 | none | live driver, draw compare |
| 9e follow-ups (act-only records, explicit dresser commit) | 9b80b09 | trs_client 156; trs_ui 1180 | none | live driver |
| 9f1 triggers to words, feeds, `TRS_INPUT=1` harness | 66296a3 | 449 (+1 ignored); trs_client 151; terraria_rs `sim::input` 6 | words equal to `SimInput.Capture` in run A (6 runs) | live window run (user's) |
| 9f2 mod registry, save point, PLAYTEST_9 | 232b3f9 | 741 (+4 ignored); trs_client 158; trs_platform 37; trs_ui 1262 | none | none (the checklist is the user's) |

Probe runs: A (`31553aa`, `d4d4384`, status `072450d`): the `input-raw` idempotency on scratch copies of `host/` and `server/`
(PASS), T1 scripts 1-5 (gameplay and UI runs; all match), the control words equal to `SimInput.Capture` on all six runs.
B (`d6d6d81`, status `a260ca9`): T2 (FNA behaviour: 50 rows agree, 5 differ and were resolved, see `fna_facts.md`), T3
(17 ticks identical to vanilla for the 9c1b script), T4 (init dump identical, load and save byte-equal), reflection of the
`Keys`, `Buttons` and keycode map (four DLL entries differ from the source and were applied). Fixes made in B are in the code
(keycode table, per-event wheel truncation, the trigger axis mapping in the probe).

### 2. Parity checklist (what is verified against vanilla, and how; what is owed)

| Area | Verified against vanilla | How | Owed |
|---|---|---|---|
| Trigger sets, words, `JustPressed` edges (keyboard, mouse, mixed, sticks, pad) | yes | T1 runs 1-5 in run A: 10, 10, 10, 12, 8, 8 ticks equal, all fields | the T1 extensions for 9a6 (text), 9a7 (lock-on), 9a8 (radials and hotbar), and a rebinding T1 session |
| Control words equal the managed host's capture | yes (6 runs) | `SimInput.Capture` against the port's words per tick | the live run |
| Key names and maps (`Keys`, `Buttons`, keycode map) | yes | reflection of the installed `FNA.dll` (run B), four DLL entries applied | the scancode table is not built (D2: keycode only) |
| Focus loss and key repeat | source read only (FNA) | `fna_facts.md`; T2 focus and repeat rows agree | whether SDL3 sends key-ups on focus loss (real window; PLAYTEST_9 B9); the repeat rate (PLAYTEST_9 B6) |
| Wheel | yes (T2) | the installed DLL truncates each event (1 to 120, 0.5 to 0) | none |
| Dead zones and the double dead zone | yes (T2 measured) | stick and trigger probe rows | none |
| Profile file and presets | yes | T4 init dump 3,372 lines identical; load and save byte-equal on a copy | none |
| Gamepad link points, pages 0-21 and the screen blocks | partly | T3 for page script 9c1b (17 ticks identical); fixture tests for every page | the T3 page dumps and the text dump for pages 0-3 and 7-21 (run with the final probe pass) |
| Producers (`SetPosition` positions) at three UI scales | no | fixture tests and the scale tests in `trs_ui` | the producer dump (owed from 9c4c on) |
| Senders: records for the same click | fixture tests | 8d battery fixtures, record tests (9e1 to 9e3) | the live driver and the batteries (10a) |
| Lock-on target choice, lock-on draw | no | Rust tests (9a7) | T1 lock-on extension; 8a recorder for the plate |
| Mod hooks | unit tests | `mod_registry` tests; vanilla file and trigger list unchanged | none |
| Save timing | unit tests | `save_settings` tests; round trip byte-equal | the user's check that the file moves only at the save point (PLAYTEST_9 E1) |
| The live `TRS_INPUT=1` run | no | the harness prints a dump line per frame | the user's play test (PLAYTEST_9) |

### 3. Vanilla crash paths: panic or no-op (open decision, question 1)

Kept as panics (the port crashes where vanilla crashes):
- `secret seeds`: an empty list (`array[0, -1]`), the most likely to be reached in play (9c7b gap 1, `UIWorldCreationAdvancedSecretSeedsList`).
- world creation: an empty group (`array3[^1]`, `array[0]`), a list id outside the list (`array[item.Id, column]`), the creative
  grid's `array[0]` with no strip 0, a grid scroll `Up` of -1 (`Points[-1]`) (9c7a and 9c7b).
- a missing point: `Points[id]` (KeyNotFoundException, including 15000); `set_position` and `pt_mut` on an absent key (9c4c, 9c8b gap 5).
- bestiary: an open one-row filter grid reads `gridPoints[w, -1]` (IndexOutOfRange; 9c8a gap 2).
- a missing named snap point (NullReferenceException in C#; 9c8a gap 3).
- emotes: `groups[num11]` (9c8b gap 5).
- nested pages: a request for a running page further up the stack (9c1b gap 2, KeyNotFoundException).
- link map: a duplicate `add`, and `travel` from a point not in the map (9c1a).
- controls: a capture on a listened bind that is missing from `KeyStatus` (9d1 gap 7).
- copy into a profile that lacks the key (9a3a gap).
- host downcast mismatch of a page handler (9c1b gap 3; a programming error, not a player path).

Changed to a no-op or an error (port differs from vanilla):
- `LockOnHelper.cs` 168 (`aimedTarget.Center` null reference): the port does not crash (accepted at the 9f1 checkpoint).
- `ConditionalAddProfile` returns `Err` where C# throws (9a3a gap 8); the caller decides.
- `LockGamepadButtons` with no profile does nothing (C# throws; not reachable after `Initialize`).
- `CycleTargetFocus` and `CycleTargetThreeDS` read -1 where C# throws on `_targets[_pickedTarget]` (a guard only; not reachable through `SetActive`).

The user's "don't crash" answer covers only the lock-on case. The question for the user is whether the other kept panics
become no-ops (each is a vanilla difference) or stay vanilla crashes. Recommendation: keep the panics (vanilla's behaviour) except the secret seeds list, where an empty list is reachable in play: make that one a no-op and record it as a difference. Decide with the 10a caller.

### 4. Open decisions for the user

1. **Crash paths** (section 3): keep the panics, or make them no-ops (a vanilla difference). Start with the secret seeds list.
2. **New-item sparkle** (`newAndShiny`, ItemSlot.cs 893 and 1621; plan 71 `## 9e follow-ups status`, gap 1): vanilla clears the
   sparkle on every click call, including the hover ticks; the act-only records (9e follow-ups, approved) no longer clear it
   on hover, so a new item keeps its sparkle while hovered until a click. Options: (a) accept it (the current build);
   (b) a hover-clear record, a new command kind (needs your approval); (c) a client-kept mirror of `newAndShiny` written into
   the snapshot (a snapshot bump, needs your approval).
3. **Profile file save timing** (new in 9f2): vanilla writes `input profiles.json` at every `SaveSettings`; the port writes it
   only when a profile write is pending. Approve this, or ask for the every-save behaviour (one line in `save_settings`).
4. **Unknown binding names kept** in `input profiles.json` (vanilla drops them): already a difference in plan 71's list.
   Approve it as an accepted difference (a row in VALIDATION_RULES, below).
5. **Mod conventions**: a mod trigger is `<namespace>:<name>`; mod pages from id 10,000; mod point ids above 22,000 (the
   vanilla point maximum). Approve, or name the convention you want (the loader is step 14).
6. **Bag grant clear at push time** (9e follow-ups gap 2): the router clears `mouseRightRelease` when it pushes the bag kind,
   and the sim's result does not come back. Accept until the grant result can return (the 10a click driver), or ask.
7. **Quick craft** stays managed until step 10b (decided at the 9f1 checkpoint; the native craft declines a quick craft). No action unless you want it earlier.
8. **Owed probe pass**: the T1 extensions (9a6, 9a7, 9a8, rebinding), the text dumps, the T3 page dumps, the producer dumps at
   three UI scales. Say when to run them (a final probe pass on scratch copies, as in run A and B).
9. **Your checks**: real-window focus loss with keys held (PLAYTEST_9 B9), the big-button Misc1 on your pad (PLAYTEST_9 C3),
   key repeat (B6), and the live run (A3 onwards). These are yours; nothing here runs them.
10. **Recorded differences** (section 5): approve the items listed there as new or changed since the 9f1 approval (the wheel row is removed; the save timing and the kept names are new).

### 5. Accepted vanilla differences (the list, with what changed)

Accepted at the 9f1 checkpoint (user, "approve all"; VALIDATION_RULES 2026-12-17): the lock-on null reference does not crash;
Steam Deck branches folded to their 1.0 values (D3); `Vector2.Normalize` may differ in the last bit; a character outside the
BMP counts once in the 100-entry text buffer; `RawMouseScale` fixed at 1.0 and the first mouse position (0, 0); request bits
with no sim consumer yet (quick buff, loadouts, `releaseDash`, the stress ball).

Changed since that approval (to amend VALIDATION_RULES):
- **Smooth wheel**: the accepted row says fractions "may round differently from FNA". The probe (run B) measured the installed
  DLL: it truncates each event, so the port matches it and the row no longer describes a difference from this DLL. Remove the
  wheel item from the accepted list (the port equals the installed FNA).
- **Senders send a record only when the handler acts** (9e follow-ups): not a gameplay difference (the sim ignores the
  records that would not act); the VALIDATION_RULES row of 2026-12-17 already names it.
- **Dresser explicit commit** (`DresserEvent::Commit`, 9e follow-ups): a `trs_ui` change; the sim's result is the same.
- **Quick craft** managed until 10b (decided): a difference until 10b (the native quick craft is declined).

New in 9f2 (pending your answer, section 4): the profile file kept names (question 4) and the save timing (question 3).

Vanilla quirks kept on purpose (not differences): the craft-big point text calls `TryQuickCrafting(22000, id)` with the absolute
id (UILinksInitializer.cs 1318), so its quick-craft hint never appears (9c5); the emote `Points[3001].Up` writes `up` starting
at 0 (9c8b); the legacy `SetupGamepadPoints` in `UIEmotesMenu.cs` 508-643 is dead in vanilla (only the port exists, tested on one
group); the `if (true)` else branch of `UIWorldCreation` is dead code (not ported).
The no-gamepad guard: the producers have none, as in vanilla (9c4c decision): records are produced whenever the draw runs.

### 6. New crates, tools, dependency edges, CALL ops, bits and layouts (for CLAUDE.md and VALIDATION_RULES.md)

Rows to add (the parent edits the files; these are the exact rows). Rows already in VALIDATION_RULES for 2026-12-17 (bits 17
and 18, kind 11 bit 27, the input decisions, the accepted differences) are not repeated.

CLAUDE.md (a line in the step list, after the step 8 paragraph):
> Step 9 (input layer, plan 71): built compile-only through 9f2 (close-out in plan 71, "Step 9 close-out"): new crate
> `trs_input` (pure Rust, depends on `terraria_rs` only), the SDL3 glue in `trs_platform`, the senders and the `TRS_INPUT=1`
> harness in `trs_client`, the gamepad link pages in `trs_input` and `trs_ui`. The live play test (`tools/PLAYTEST_9.md`) and
> every page and visual check are the user's; the probe runs A and B ran on scratch copies only.

VALIDATION_RULES.md (new rows, one per line, in the table format):
| 2026-12-17 | Step 9 crates and edges (plan 71 close-out): new crate `trs_input` (pure Rust; depends only on `terraria_rs`); `trs_client` depends on `trs_input` (new edge, 9e1) and `trs_input` on `terraria_rs` (9f1); `trs_platform` depends on no `trs_input`, `trs_ui` on neither. SDL types stay in `trs_platform`. |
| 2026-12-17 | Step 9 tools (plan 71): `tools/gen-input-triggers.py`, `gen-input-presets.py`, `gen-gamepad-ids.py`, `gen-input-tables.py` and `.sh` (generated Rust tables, each with `--check`); probe builds `tools/build-input-probe.sh` (T1), `build-fna-probe.sh` (T2), `build-input-profile-probe.sh` (T4), `build-ui-link-probe.sh` (T3) and their C# under `csharp/spike/headless/`; `tools/input-check.py` (diff of a T1 dump); the rewriter mode `input-raw` (not applied to `server/` or `host/`; the probe runs used scratch copies). |
| 2026-12-17 | Step 9 command kinds and CALL ops (plan 71, approved in their batches): kinds 2-22 have live senders in `trs_client` (kinds 2-10 in 9e1, 11 and 12 in 9e2, 13-22 in 9e3); no new kind. CALL op 14 (`SLOT_FX_REFORGE_APPLY`) is the reforge path of kind 12 (plan 70 decision 90). No new CALL op in step 9. |
| 2026-12-17 | Step 9 layouts (plan 71): no snapshot change; `trs_ui` gains `DresserEvent::Commit` and `LinkPointOut`, and the modules `loadout_buttons`, `equip_page_buffs`, `inventory_icons`, `stack_to_chests`, `achievement_advisor` (the 9c4d parts); `trs_input` gains the mod registry (ids from 10,000 for pages, `<namespace>:<name>` triggers; `mod_registry.rs`). The file `input profiles.json` keeps binding names it does not know (a mod's) and writes them back; it is written at the settings save point only when a write is pending. |
| 2026-12-17 | Step 9 mod hooks (plan 71, Mod-readiness): a mod adds a trigger with a default binding per stored mode, adds a page with `register_mod_page` (page id at least 10,000 and above the vanilla maximum 1005; point ids above 22,000), and reads its trigger from `key_status`. A mod trigger has no sim input word; a mod that needs a sim effect uses a command kind from 256. |
| 2026-12-17 | Step 9 accepted differences, added with the close-out (to be approved): profile binding names not in the table are kept in the file (plan 71, Mod-readiness); the profile file is written at the settings save point only when a write is pending (not at every `SaveSettings`). The smooth wheel row of the 9f1 approval is removed: the port matches the installed FNA.dll (per-event truncation, probe run B). |

### 7. Handoff to step 10

What 10a needs, in the order the client's frame runs it (the functions named are the step 9 ones):

1. **Platform events:** `poll_events` into a `Vec<Event>`; `RawInputCollector::push` per event; `snapshot()` once per tick
   (the `RawInput`). Text input is on only while a text box has focus (`start_text_input`/`stop_text_input`, decision 127).
   Gamepads: the SDL3 glue (9b3) gives `GamepadState` per tick, first connected of four (D8); no rumble (D5).
2. **Input tick:** `InputState::run_input_tick` (`input_update.rs`, UpdateInput) with `InputEnv` (the caller facts) and the
   profile state; `reset_controls` before each non-chat `controls_from_triggers` (9f1 fixed this; the words runner shows it).
   `controls_from_triggers` / `controls_from_triggers_during_chat` (`controls.rs`) produce the `IN_*`, `REQ_*` words; the bits
   17 and 18 come from `mouseInterface` and `blockMouse`. `selected_item` (9a8) and the light readings come from the caller.
   One tick per frame today (9f1 gap 7); a frame with several ticks needs the loop to call the tick each time.
3. **Navigator:** `UiLinkNavigator::update(cx, triggers)` with a `NavCx`, then `reset_flags_end`, then `process_changes`.
   `set_position` records out values (`NavigatorOut.positions`); `apply_positions` writes them. **10a needs an immediate write
   on the navigator** (`set_position` must write now, the closest-point read follows; 9c7a gap 1, repeated in 9c8a and 9c8b).
4. **Draw pass:** each page's draw returns its `LinkPointOut` values (`{ id, position }`), empty without a gamepad (no guard, as
   vanilla). Apply them in the draw's order with `apply_positions`.
5. **Click router (`click_router.rs`), per tick:** `route_inventory_sort` before the slots, then `route_slot` for the hovered slot,
   then the queue `fill`; `clocks.end_draw(mouse_left, mouse_right)` at the end of the draw; `pause()` on pause. Take the DONE
   `stackSplit` of kind C back into `StackSplitClocks` (9e follow-ups, gap 4). The bag and swap clear at push time (question 6).
6. **Senders (`senders.rs`):** the collector takes the UI out events of the frame and writes up to four `PlayerLocalCommand`
   records into `PlayerLocalInput` (kinds 2-22). Kinds 16-22 decline in multiplayer until step 13 (the sender still sends).
7. **Profiles and the save point:** `InputProfiles::initialize` then `load()` (the file), then `ModRegistry::extend_profiles`;
   `TriggersPack::initialize` then `extend_set` for each set; `save_settings(profiles, state, config_saved)` after the
   `config.json` write at each `SaveSettings` site (Main.cs 4363, 4732, 19980, 42749, 48955, 49600, 49633, 50882, 51200).
   `apply_controls_outs` for the controls screen's outs (it marks the file dirty; it does not write).
8. **Link pages:** every page through `link_navigator::register_page` (the 9c4-9c8 pages, the page registrations of their
   modules) or `mod_registry::register_mod_page` for a mod page. `link_points.rs` (trs_client) already registers page 1000 for its
   tests only.
9. **Accessors the screens must expose (10a; none added in step 9):**
   - `CharSelectScreen`: `back`, `new`, `container` (private today), the player count `players` (pub); the snap points
     `Play`, `Favorite`, `Cloud`, `Rename`, `Delete` per player id are registered by the caller (9c7a).
   - `WorldSelectScreen`: `back`, `new`, `container`, `worlds`, `item_count()`; the snap names `Play`, `Favorite`, `Cloud`,
     `Seed`, `Rename`, `Delete` per world (9c7b).
   - `WorldCreationScreen`: `nodes` (pub) with `back`, `create`, `random_name`, `name_plate`, `seed_plate`, `advanced_seed`; the
     snap names `Back`, `Create`, `RandomizeName`, `Name`, `RandomizeSeed`, `Seed`, and the groups `size` and the rest (9c7b).
   - Controls: `uilist`'s `get_snap_points` and `list::clipping_rectangle`; the centres of the seven buttons (`button_back`,
     `button_keyboard`, `button_gamepad`, `button_profile`, `button_vs1`, `button_vs2`, `button_style`); the slider rows'
     gamepad action: call `slider_gamepad_action` for the hovered `slider_id` (`UIKeybindingSliderItem` 105-108; not wired, 9c8a).
   - Bestiary: the snap points "Entries", "Filters", "SortSteps" are set; the seven others are not (9c8a); `TryMovingPages` is in
     `pages_bestiary.rs`.
   - Emotes: `GetSnapPoints()` in tree order with `Group g` snaps mapped to `ElementPoint`; the back panel's inner centre; the
     `_container` clipping rectangle (9c8b).
   - Achievements: the back panel's inner centre, `_outerContainer`'s inner centre, the four `_categoryButtons` inner centres; on
     activate, `on_activate_change_point(PlayerInput.UsingGamepadUI)` and `ChangePoint(3002)` if `Some`; the caller writes
     `Shortcuts.BackButtonCommand` and `FANCYUI_HIGHEST_INDEX` (9c8b).
10. **Unported draws (DEFERRED to 10a, with their producers):** `ChestUI` draw (500-505), `BannerClaimingUI` (11002), the
    clothes window (2800-2813), the Main-side NPC chat buttons (2500-2503), the main menu's `MenuItemPositions` and point 2000
    (the menu draws do not fill them yet), `IngameOptions` tabs and rows (2900, 2930), the creative toggle (311), the house icons
    (600+, `DrawNPCHousesInUI`), the new-crafting guide slot (NewCraftingUI 443), the colour picker and volume and background
    sliders of the menu tail (52244-52739). The port's new-crafting material scale (NewCraftingUI 567-568 uses
    `Main.inventoryScale`) is a step 8 check to make before 10a.
11. **Caller of the sort button and slots:** the inventory caller (10a) computes `link_point_id` through
    `gamepad_point_for_slot` (9c4c2); the slot draw takes it.
12. **`TRS_INPUT` switch-over:** keep `TRS_INPUT=1` as the harness until 10a has the layer driver (steps 1-7 above). Then the
    keyboard handler of the old client is replaced by the layer, behind the same switch, and the switch becomes the default
    only after the user passes `tools/PLAYTEST_9.md` (sections B and C at least). Nothing is switched on by a run.
13. **Dead zones (measured, T2; plan 71 "Answers after the FNA read"):** a raw left stick must exceed about 0.4217, right about
    0.4600, a trigger about 0.2215 before its bit sets; the processed value is tested again against the same dead zone (vanilla's
    double dead zone). Keyboard: keycode mode, no layout hint (D2). Focus loss: keys are not released by the port (FNA's rule);
    confirm with PLAYTEST_9 B9.
14. **Sim consumers still missing (9f1 gaps 1-3):** quick buff, loadouts, `releaseDash`, the stress ball (request bits set, no
    sim effect); `SelectedItemState` (caller values); light readings (not in the words).
15. **Known open items for 10a:** `write_position` immediate (item 3); the navigator's `NavigatorOut` deferred path; the caller's
    `Shortcuts` writes (9c6b); the menu's point 2000 (9c6c: the handler and the tail write the same id, the caller applies the one
    the frame wants; vanilla writes both, the second wins).

## Probe run C status (2026-12-17)

Scope: the T3 page dumps (`csharp/spike/headless/ui_link_pages_script.tsv`, 31 pages, 56 state rows plus `init`, 57 dump rows
per page). Scratch only: the probe built from the real `host/`, `csharp/` and `tools/` sources into a scratch folder (the build
script copied to the scratch folder with `OUT` changed, `reports/` untouched); the run folder is a scratch copy of the Mono
run folder with the probe's exe and launcher renamed to `UiLinkProbe.exe` / `UiLinkProbe.bin.x86_64`; no real saves, no sandbox,
no real `input profiles.json` (the probe's save folder is the scratch one). `pgrep` clean after the runs. Code commit a3277bf
(explicit paths: `UiLinkProbe.cs`, `DrawRecordProbe.cs`, `pages_containers.rs`, `pages_equipment.rs`, `tools/ui-pages-check.py`).
This status: a second commit. Result: **not matched; STOP** (per the probe-run brief). No vanilla difference was accepted.

**Probe setup fixes (run C, in the probe, decided from the C#)**
1. The page run must happen after `Game.Run`: `NewCraftingUI` and its UIText need `Main.Assets` and the fonts. The run is now in
   `DrawProbeGame.Draw` through the static hook `DrawProbeGame.PagesHook` (a new line in `DrawRecordProbe.cs`; other probes do not set it).
2. `Main`'s constructor objects (`_achievements`, `_achievementAdvisor`, Main.cs 10805-10806) and `PlayerInput.Initialize` (as
   `InputProbe.cs`) are created; the font assets via `AssetInitializer.LoadFonts` (reflection, as `UiLayoutProbe.cs`).
3. Base state `gameMenu` off. Vanilla's master-mode accessory slot is shown while `Main.gameMenu` is on (Player.cs 12668-12691),
   so the earlier `gameMenu = true` changed `extra`. Menu rows set it (`game_menu`).
4. `extra` is settable: the item types of `armor[8]` (demon heart) and `armor[9]` (master mode) (Player.cs 4261-4277; difficulty
   is Classic without a world file, so the flags cannot do it).
5. `tile` is settable: a `TEDisplayDoll` or `TEHatRack` under probe id 7001 in `TileEntity.ByID`, the anchor pointed at it
   (`PlayerInteractionAnchor.GetTileEntity`, DataStructures/PlayerInteractionAnchor.cs 32-40).
6. `ApplyState` no longer parses every value as an int (`tile=doll` threw a FormatException).

**Rust fixes (decided from the C#)**
1. Chest page (page 4): no `IsValidEvent` existed. Added `cp6.IsValidEvent` (UILinksInitializer.cs 745): `playerInventory && chest != -1 && !NewCraftingUI.Visible`.
2. Hat rack (page 21): the test `hat_rack_has_no_validity_event` asserted no validity event, which contradicts cs 835
   (`uILinkPage3.IsValidEvent`: `playerInventory && GetTileEntity() is TEHatRack`). Added the handler; the test now checks the rule.
   (The display doll page 20 already had its handler; its rows match after fix 5.)

**Tests:** `timeout 500 cargo test --release --lib -p trs_input`: 741 passed, 0 failed, 4 ignored. `cargo build --release --workspace`: finished.

**Results** (`tools/ui-pages-check.py`; rows = 57 per page; a row matches when the page's lines equal vanilla's)

| Page group (ids) | Rows matched | Fixed (commit) | Not matched: first cause (C# read) | Not reachable |
|---|---|---|---|---|
| 0 inventory | 52/57 | probe 1-6 (a3277bf) | shop rows: vanilla `page=0` valid 0 and left 24, Rust valid 1 and left 9 (vanilla `playerInventory` is 0 after the shop row; source not found: candidates Player.cs 5007/5027, Main.cs 41984 not read) | none |
| 1 coins | 54/57 | probe | shop row: `playerInventory` side effect as page 0 | none |
| 2 ammo | 57/57 | probe | none | none |
| 3 armour | 40/57 | probe | menu and side rows: points 107-129 `down` and `left` (120-129 left 1550-1566 vs Rust -3/1550 shift) (cs 585-600 loop, extra and side rules) | none |
| 4 chest | 57/57 | a3277bf (validity) | none | none |
| 5 reforge | 57/57 | probe | none | none |
| 6 housing | 57/57 | probe | none | none |
| 7 equipment | 57/57 | probe | none | none |
| 8 tabs | 50/57 | probe | shop row `right` 24 vs 9 (`PageOnRight`); menu row point 308 `up` 108 vs 107 | none |
| 9 craft small | 1/57 | none | base row point 11001: vanilla `left -1, down 11003`, Rust `left 12000, down -1`; `down` needs `InPipCrafting` true at base (`PipsCurrentPage` defaults to Recipes, Main.cs 1796, 2929-2938; cs 1241), the fixture has it false; `left` 12000 comes from another Rust link (not read) | `in_pip` state: `PipsCurrentPage` is a public static field, settable (not done) |
| 10 craft big | 57/57 | probe | none | none |
| 11 hair | 56/57 | probe | hair style list: point 2611 `right` -4 vs 2612 (not read) | none |
| 12 hair colour | 57/57 | probe | none | none |
| 13 shop | 56/57 | probe | shop row validity (see 0) | none |
| 14, 15 clothes | 57/57 | probe | none | none |
| 16 PVP | 48/57 | probe | side and extra rows: points 1557, 1570 `right` and `up` (cs 1585-1660 link rules) | none |
| 17 info accessories | 23/57 | probe | side rows: points 1558-1563 `down` 1557 vs 1570 (cs 1660 and the advisor rule) | `advisor` (see readback) |
| 18 builder accessories | 57/57 | probe | none | none |
| 19 buffs | 57/57 | probe | none | none |
| 20 display doll | 57/57 | probe (tile key, fix 5) | none | none |
| 21 hat rack | 57/57 | a3277bf (validity) + probe (tile key) | none | none |
| 22 banners small | 54/57 | probe | banner rows (not read) | none |
| 23 banners big | 45/57 | probe | `left` 0 vs 8 in 12 rows (not read) | none |
| 24 new crafting | 3/57 | probe | `current` 20030 (vanilla) vs 20000 (Rust) in 54 rows: vanilla sets the current point in a page handler (not read) | none |
| 1000 main menu | 57/57 | probe | none | none |
| 1001 options left | 55/57 | probe | options-right rows: points 2900-2904 `up` and `down` (cs 1500-1560 rules, not read) | none |
| 1002 options right | 56/57 | probe | none beyond 1001 | none |
| 1003 NPC chat | 54/57 | probe | NPC chat rows (not read) | none |
| 1004 fancy UI | 57/57 | probe | none | none |
| 1005 creative menu | 55/57 | probe | creative rows: `valid` (creative_menu) | `creative_blocked` (see readback) |

Totals: 1,176 read-back keys checked, 27 differ. Dump lines: 716,611 vanilla dump lines against 716,604 Rust lines (the 7 extra
vanilla lines are the probe's own output lines, `[RUST] bridge up`, `SDL Video Driver`, `[draw-probe] done`, and the rest of the
probe's console output).

**Read-back differences (vanilla value vs fixture)** (`[ui-pages-readback]`, the keys vanilla computes):
- `creative_blocked` (vanilla `CreativeUI.Blocked`, CreativeUI.cs 47-64: talk NPC, new crafting UI, chest and tile anchor): vanilla
  1 when a chest is open (chest_open, shop_chest, chest_bank rows, options and npc chat rows). The fixture sets the key directly, so
  the rows where it is 0 but should be 1 (or the reverse, `journey_blocked`: vanilla 0 with no tile entity, fixture 1) are
  inconsistent. Next: the fixture derives the value from the rule, and the blocked row sets `talk` (reachable) instead.
- `advisor` (`HasAvailableCardToDisplay`, needs cards with achievements in the world): not reachable by the probe, vanilla 0 in 4 rows
  where the fixture says 1 (side_extra2, extra1_info6, pvp_side..., tabs_side_extra2). The 17 and 1001 rows depend on it.
- `in_pip` (`InPipBanner`, `PipsCurrentPage`): reachable (public static field), not set yet: vanilla 0 in reforge, creative, craft_40_pip.
- `player_inventory`: vanilla 0 after the shop, creative and banner rows (a page or a navigator write, not read); the fixture keeps 1.
- `builder` (rack row): vanilla 0, the fixture's `builder=2` (the row's key sets `Shortcuts.BUILDERACCCOUNT`; vanilla does not keep it, not read).

**Comparer:** `tools/ui-pages-check.py <vanilla.raw> <rust.dump> [--script <tsv>]` (committed, a3277bf): row split at `init` / `state`,
first differing line with page, point and field; read-back check against the fixture base (its `BASE` table must match `ResetBase`
and `reset_base`). Exit 1 on any difference.

**First differing line (STOP evidence):** row `base`, line 272: `point=11001 enabled=1 left=-1 right=-1 up=-1 down=11003` (vanilla) against
`point=11001 enabled=1 left=12000 right=-1 up=-1 down=-1` (Rust). Cause for `down`: `InPipCrafting` at base (see page 9). Cause for `left`: not read.

**Not done / open**
1. Read the C# for pages 3, 8, 9 (`left` 12000), 11, 16, 17, 22-24, 1001, 1003 and the page 0 `playerInventory` side effect; the link groups above each need their rule.
2. Model the in-pip state (`PipsCurrentPage`) and `creative_blocked` by the rule; probe-set `in_pip` and `talk`.
3. `advisor` needs an achievement card in the advisor (not set); decide whether the fixture keeps it read-back only.
4. `write_pages_dump` is not in the run list of the other probes; the Rust dump file lives in scratch only.
5. The probe is not built in `reports/` (scratch only, as the brief).

**Handoff:** the page dumps are not matched. The next probe run starts from the first differing line above (page 9, base row) and the
table. No vanilla difference was accepted; the rows marked not matched are open, not approved.

## Probe run C2 status (2026-12-17)

Scope: the T3 pages 9 craft small, 24 new crafting, 11 hair, 22 banners small, 23 banners big and 13 shop (run C3 had the
shared probe file and the other pages). Scratch only: the probe built from the real `host/`, `csharp/` and `tools/` sources
into `probeC2/` (copy of the build script with `OUT` changed, copy of the run folder, `cycle.sh`); the run is the vanilla pages
run and `write_pages_dump` in `rust/`, compared with `tools/ui-pages-check.py` (`diffsum.py` lists the first differing line of
each signature). No real saves, sandbox or `input profiles.json`. `pgrep` clean after the runs. The last vanilla run was built
from a scratch copy of `UiLinkProbe.cs` in which one line of run C3's advisor edit (line 131, not compiling at that moment) was
replaced by an empty card list; the advisor cards affect page 17 and the advisor rows only, not the pages below.

**Commit 60e58c8** (explicit hunks, Rust and the fixture row): `pages_inventory.rs` (base `InPipCrafting` true, `Main.cs`
1796 and 2929-2938; page 24 entered on the open, `NewCraftingUI.OnActivate` `ChangePage(24)`, cs 911-921),
`pages_crafting.rs` (page 24 EnterEvent: 20030 with no recipes, 20020 in the guide menu, else 20000; cs 273-282),
`pages_containers.rs` (the classic craft test sets its not-in-pip state; new test for the page 24 enter), and the fixture row
`craft_40_pip` (no chest open, no banner page: vanilla read-back `chest_ui` 0 and `in_pip` 0). Tests: `timeout 500 cargo test
--release --lib -p trs_input`: 745 passed, 0 failed, 4 ignored; `cargo build --release --workspace`: finished.

**Probe-side setters (uncommitted, in `csharp/spike/headless/UiLinkProbe.cs`, in the working tree with run C3's work):**
`ResetBase` sets `SetBannersAvailable(false)`, `SetHairstyleCount(-1)` and the crafting grid Modern
(`Player.Settings.CraftingGridControl`, Player.cs 363); `ApplyState` handles `banners` (`BannerSystem.claimableBanners`, then
vanilla's own private `UpdateAndGetClaimableItemsCount`, BannerClaimingUI.cs 200-226), `hair_styles` (the public
`Main.Hairstyles.AvailableHairstyles` list, styles 0..N-1, the start list restored), `craft_classic` (the grid setting).
Not committed here because the file holds run C3's uncommitted hunks; the run C3 commit should include these hunks.

**Results** (57 rows per page; rows matched before and after, the second column is the probe state above):

| Page | Before | After | Fix | Residual (first cause) |
|---|---|---|---|---|
| 9 craft small | 1/57 | 44/57 | 60e58c8 (base in-pip; grid setter) | `banners_small`, 13 rows: `current` vanilla 1500, Rust 1501. cs 1206-1208 moves 1500 to 1501 only with `OverridePoint == -1` and the page valid; vanilla's page is valid in that row (`player_inventory` 1) and the point stays. Not traced (`OverridePoint` is written by `ChangePoint`, UILinkPointNavigator.cs 142 and 530) |
| 24 new crafting | 3/57 | 57/57 | 60e58c8 | none |
| 11 hair | 56/57 | 57/57 | `hair_styles` setter | none |
| 22 banners small | 54/57 | 57/57 | `banners` setter | none |
| 23 banners big | 45/57 | 45/57 | none | 13 rows: `left` vanilla 0, Rust 8 (cs 2063 `IsValid` needs `PipsUseGrid`; vanilla finds it false although the row sets `pips_grid=1`). Writers of `PipsUseGrid` in the page path: uILinkPage9.EnterEvent (cs 2026), cp22.LeaveEvent (cs 2060), `TryChangePipsPage`; not traced which one runs |
| 13 shop | 56/57 | 57/57 | run C3's base change (`playerInventory` set after the crafting close, `ResetBase`) | none |

**Read-back:** `player_inventory` is 1 in the shop and banner rows now (vanilla read 0 there from the crafting close, the
C3 base change removes it). The page 9 and page 13 `valid` differences that run C2 first saw are gone with it.

**Open (not approved):** the two banner-row residuals (page 9 `banners_small` `current`, page 23 `banners_big` `valid` and
`left`) are page-change effects in vanilla that the probe does not reproduce; the cause is the navigator's enter and leave
order in those rows, not the page rules. No vanilla difference was accepted.

**Handoff:** trace the navigator's enter and leave calls in the `banners_small` and `banners_big` rows (first differing lines:
the `page=9 current` line of `banners_small`, the `page=23 valid` line of `banners_big`), then commit the probe setters
with the run C3 probe commit.

## Probe run C3 status (2026-12-17)

Scope: the pages left open by probe run C (the armour, PVP, info accessories, tabs, inventory, coins and shop pages, the
read-back differences and pages 1001 and 1003). Scratch only: the probe built from the real `csharp/` and `host/` sources into
a scratch folder (`probeC/dbg`, the build script copied with `OUT` changed; the run folder a scratch copy of the Mono run folder
with `UiLinkProbe.exe` and its launcher); no real saves, no sandbox, no real `input profiles.json`. `pgrep` clean after the runs.
The other probe agent's uncommitted hunks in `UiLinkProbe.cs` (banner, hair and crafting-grid setters) and `pages_inventory.rs`
(the page 24 enter) were present during the runs and are NOT in the code commit: they stay with that agent to commit. Code commit 244d6aa (explicit paths: `UiLinkProbe.cs`, `ui_link_pages_script.tsv`, `links_initializer.rs`,
`pages_equipment.rs`, `pages_inventory.rs`, `tools/ui-pages-check.py`), built on c369ebf. This status: a second commit.

**Causes and fixes (decided from the C#; no vanilla difference accepted)**
1. Shop row (page 0 valid 0, left 24) and the other rows after `chest_new_crafting`: `ResetBase` closes an open crafting UI
   (`CloseNewCrafting`), and `NewCraftingUI.Close` sets `Main.playerInventory = false` (NewCraftingUI.cs 874). The base set
   `playerInventory = true` before that call, so every row after a crafting row started with the inventory closed. The base
   value is now set after the close (probe fix). This was the "source not found" of run C: not a shop effect (instrumented run,
   `[dbg]` lines in scratch: inventory false right after `ResetBase`).
2. The menu rows leaked into later rows: `talkNPC` (into `options_left`, which made page 1003 valid), the options window (into
   `creative_menu`, which made page 1001 valid), the options category, the navigator's `CurrentPage`, the NPC chat and options
   shortcuts. `ResetBase` now sets their start values (UILinkPointNavigator.cs 22-28, Main.cs, IngameOptions.category 0).
3. Advisor (pages 16, 17, 3, 8): the cards are made as vanilla does (Main.cs 11030-11031: `AchievementInitializer.Load`, then
   `AchievementAdvisor.Initialize`), kept as the start list; the `advisor` key puts them back (1) or empties the list (0). So the
   advisor is reachable, not unreachable as run C said. The space rule (Main.cs 3019-3031) is derived in the fixture.
4. `extra` (page 3 menu rows, page 8 `up` 108 vs 107, page 16/17 rights): vanilla shows the master mode slot while `Main.gameMenu`
   is on (Player.cs 12930-12939, classic mode), so the count is 1 in the menu rows with the setting at 0. The fixture derives the
   shown count (`extra_slots_shown`, used by pages 3, 8, 16, 17 and the info rule); the probe key stays the armour-type setting.
5. `in_pip` (page 8 reforge `right` 9 vs 23, the creative and craft rows): `PipsCurrentPage` is public and is now set by the key
   (Banners for 1, Recipes at base, Main.cs 1796, 2941-2950). The fixture sets `InPipCrafting` to `!in_pip` (Main.cs 2929-2938).
6. `creative_blocked` (read-back, 15 rows, and page 0 row 40 on `journey_blocked`): derived from `CreativeUI.Blocked`
   (CreativeUI.cs 47-64) in the fixture (`creative_menu_blocked_rule`). The TSV row `journey_blocked` now sets `talk=5` (a talk
   NPC blocks), not the key; the Rust test `page0_journey...` uses the same state.
7. Comparer (`tools/ui-pages-check.py`): read-backs were matched by row name, and `rack` names two rows (the first row's expected
   `builder` came from the second). Now matched by TSV position, and the expected values are derived where vanilla derives them
   (`extra`, `creative_blocked`, `advisor`).

**Results** (`tools/ui-pages-check.py`, 57 rows per page; before = run C table)

| Page | Rows before | Rows now | Fix | Residual |
|---|---|---|---|---|
| 0 inventory | 52/57 | 57/57 | 1, TSV `journey_blocked` (`talk=5`) | none |
| 1 coins | 54/57 | 57/57 | 1 | none |
| 3 armour | 40/57 | 57/57 | 3, 4 | none |
| 8 tabs | 50/57 | 57/57 | 4, 5 | none |
| 13 shop | 56/57 | 57/57 | 1 | none |
| 16 PVP | 48/57 | 57/57 | 3, 4 | none |
| 17 info accessories | 23/57 | 57/57 | 3, 4 | none |
| 1001 options left | 55/57 | 57/57 | 2 | none |
| 1003 NPC chat | 54/57 | 57/57 | 2 | none |
| 1005 creative menu | 55/57 | 57/57 | 2, 6 | none |

Read-back: 1,176 keys, 0 differ (was 27). Whole dump: 44 of the 57 state rows are equal in full; the other 13 differ only on
pages 9 and 23 (no differing line on any other page in any row). Page 9 (`current` 1500 vs 1501 in 13 rows from
`banners_small`) and page 23 (`left` 0 vs 8, `valid` in 13 rows from `banners_big`) still differ; both are in the other probe
agent's scope (craft small, banners) and are not changed here.

**Tests:** `timeout 500 cargo test --release --lib -p trs_input`: 745 passed, 0 failed, 4 ignored (on the working tree at the time
of this status, which includes the other agent's commit c369ebf). New tests in `links_initializer.rs`: `creative_menu_blocked_follows_the_anchor_chest_and_talk_rule`,
`extra_slots_shown_adds_the_master_slot_in_the_menu`, `advisor_space_rule_needs_a_card_and_not_side_with_nine_info`. The
`craft_small_update_with_forty_recipes_in_the_classic_grid` test failed once in the working tree (its `reset_base` carried an
uncommitted `in_pip_crafting: true`); it passes now that the other agent's commit is in. `cargo build --release --workspace` was
not rerun for this status. The probe built with `csc` (0 errors) both from the working tree and from the staged `UiLinkProbe.cs`.

**Not run:** the Rust dump and the vanilla probe were run as the probe-run brief allows (scratch only); no hash, sweep, play or
live run. The commit was made from staged blobs (HEAD plus my hunks only, because the other agent's hunks share three files); the
staged `pages_inventory.rs` was not built alone.

**Open questions**
1. `in_pip` also sets `InPipCrafting` in the fixture (`!in_pip`). The other probe agent's page 9 rows depend on `in_pip_crafting`;
   they should check that their `craft_40_pip` row (TSV, c369ebf side) still means what it says.
2. The uncommitted hunks in `UiLinkProbe.cs` (banner and hair helpers) belong to the other agent; they were not committed here.

**Handoff:** pages 0, 1, 3, 8, 13, 16, 17, 1001, 1003 and 1005 match, read-backs match. The residual is pages 9 and 23 (13 rows
each), the other probe agent's pages; start from `banners_small` (page 9 `current`) and `banners_big` (page 23 `left`/`valid`).

## Probe run C4 status (2026-12-17)

Scope: the two residuals of run C2/C3 (page 9 `banners_small` `current`, page 23 `banners_big` `left` and `valid`). Scratch
only: the probe built from the real `host/`, `csharp/` and `tools/` sources into `probeC4/` (copy of the build script with `OUT`
changed, copy of the run folder, the TSV copied to `probeC4/script.tsv`); a traced copy of the probe (navigator statics printed
per page update, banner rows only) was used to read the cause and is not committed. No real saves, sandbox or `input profiles.json`.
`pgrep` clean after the runs.

**Causes (read from the C# and the trace; the brief's guess was wrong for page 23)**
1. Page 9 `banners_small` `current` (1500 vanilla, 1501 Rust): a probe-state effect, not a page rule. `ResetBase` closes the open
   crafting UI (`NewCraftingUI.OnDeactivate`, cs 919-923: `ChangePoint(1500)`), which leaves the navigator's `OverridePoint` at 1500
   and `OldPage` at 9. The probe never runs the navigator tick that clears `OverridePoint` (UILinkPointNavigator.cs 312), so page 9's
   step rule (cs 1186, `OverridePoint == -1`) was skipped in vanilla. The Rust side has no close, so it took the step.
2. Page 23 `banners_big` `valid` and `left` (vanilla invalid, `left` 0): the writer is not `uILinkPage9.EnterEvent` (that is page 22;
   its enter, cs 2024-2027, is not reached in this row). The trace shows page 9's own update calling `ChangePoint(1501)` (cs 1206-1208)
   while the navigator is on page 1000: `ProcessChanges` (cs 535-556) switches to page 9 and runs `cp11.EnterEvent` (cs 1294-1296),
   which sets `Main.PipsUseGrid = false`. Page 23 then fails `IsValid` (cs 2063). The Rust harness called each page directly, so
   a `ChangePoint` only queued a point request and never switched the page.

**Fixes (commit 32f08c2; explicit paths: `UiLinkProbe.cs`, `link_navigator.rs`, `pages_inventory.rs`)**
- Rust `link_navigator.rs`: `probe_valid_and_update(cx, id)`: `IsValid()` then `Update()` through the navigator's view (the same
  `call_page` that the navigator's own calls use), so a page handler's `ChangePoint` runs `ProcessChanges`.
- Rust `pages_inventory.rs` `run_page_script`: each row sets the navigator's `current_page`, `old_page` and `override_point` from the
  row base (page 0, OldPage 1000, no override) and the keys, runs the page loop through `probe_valid_and_update`, and reads the three
  statics back into the facts after each page (the page rules read them there).
- Probe `UiLinkProbe.cs` `ResetBase`: the crafting close is undone after it (page 9's point kept, `OverridePoint` -1, `OldPage` 1000,
  `PipsUseGrid` false), so the row starts from the base. This is a probe-state decision: the rows carry only their own keys and the
  Rust side has no close model. Decision for the user if the close itself is to be modelled instead (a row after an open crafting UI).
- Tests (derived from the C#, not the dump): `banners_big_page_9_change_point_enters_page_9_and_clears_the_grid` (cs 1206-1212,
  1294-1296, 2063) and `banners_small_row_keeps_page_9_and_page_23_stays_invalid_without_the_grid` (cs 1206-1208, 2063).

**Results** (`tools/ui-pages-check.py`, all 31 pages, 57 rows each; the read-back keys: 1,176)

| Page | Rows matched before (C3) | Rows matched now | Fix | Residual |
|---|---|---|---|---|
| 9 craft small | 44/57 | 57/57 | 1, 2 | none |
| 23 banners big | 44/57 | 57/57 | 2 | none |
| every other page (0-8, 10-22, 24, 1000-1005) | 57/57 | 57/57 | none (the navigator change is covered by the same rows) | none |

Totals: 57 of 57 state rows equal in full (716,604 Rust lines against vanilla); read-back: 1,176 keys, 0 differ. Vanilla dump:
`probeC4/vanilla-pages.raw`; Rust dump: `probeC4/rust-pages.dump`; TSV copy: `probeC4/script.tsv`.

**Tests:** `timeout 500 cargo test --release --lib -p trs_input`: 747 passed, 0 failed, 4 ignored (was 745; +2 new). `cargo build
--release --workspace`: finished. The probe built with `csc` 0 errors (warnings 715, the same as before).

**Not run:** no oracle, sweep, play or hash run. The traced copy (`[trace]` lines) was run once to read the cause; the committed
probe file has no trace lines. The scratch probe's `ResetBase` comment wording differs from the committed one (code identical).

**Open questions**
1. Modelling the crafting close (`OnDeactivate` `ChangePoint(1500)`) in the Rust page harness instead of undoing it in the probe base:
   decide whether the probe base or the Rust model should carry the close (the close also enters page 9 in vanilla).
2. The probe runs every valid page's `Update()` each row, which the real navigator does not (it updates `CurrentPage` only). The page
   switches that follow (page 9 entering from page 1000) are a consequence of that probe loop, so they are compared as the probe
   defines them, not as a live game tick.

**Handoff:** the page dumps match for all 31 pages (57/57 rows, read-back 0). Next: the open questions above, then the visual and
play checks, which stay with the user.

## Answers on the step 9 close-out questions (user, 2026-12-17)
1. **Crash paths: "No-op seeds only".** The empty secret-seeds list (`UIWorldCreationAdvancedSecretSeedsList`) becomes a no-op: a recorded VANILLA DIFFERENCE. All other panics stay as vanilla's crashes.
2. **New-item sparkle: "Hover-clear command".** A new small command kind clears `newAndShiny` (the clear vanilla does at ItemSlot.cs 893/1621). The client sends it only on a hover tick where the hovered slot's item has `newAndShiny`. Needs the next free kind number, a C# executor through `tools/rewriter` only and a registry row. NO snapshot bump; if it needs one, or a new CALL op beyond a plain executor: STOP and ask.
3. **Profile save: "Match vanilla".** `input profiles.json` is written at every `SaveSettings` (not only when pending), as vanilla does. Tests use copies only.
4. **Approve all:** unknown binding names kept in the profile file (accepted difference); mod conventions as proposed (`<namespace>:<name>` triggers, mod pages from 10,000, mod points above 22,000); the bag-click `mouseRightRelease` clear at push time accepted until 10a; the wheel item is removed from the accepted-differences list (it matches the installed FNA.dll); the owed headless probe pass runs now on scratch copies (T1 extensions for 9a6/9a7/9a8 and rebinding, the text dumps, the T3 page dumps (done: run C4), the producer dumps at three UI scales). The user's own checks (B9, C3, B6, A3 onward) wait for them.

## Close-out fixes status (2026-12-17)

Code commit 7c26917 (explicit paths: `pages_world_screens.rs`, `controls_glue.rs`, `input_state.rs`). This status: a second
commit. Compile-only: `cargo build --release --workspace` finished (no new warning from `trs_input`); `timeout 100 cargo test
--release --lib -p trs_input`: 749 passed, 0 failed, 4 ignored (741 before: +8 from the new and split tests). No C# changed, no
rewriter, no snapshot, no input bit, no CALL op, no command kind, no dependency. No probe, oracle or game run. `pristine/`
not touched. The working tree has another agent's uncommitted `rust/crates/trs_input/src/pages_menus.rs`: not committed here.

**Fix 1: empty secret seeds list is a no-op (close-out answer 1, VANILLA DIFFERENCE)**
- `pages_world_screens.rs::setup_secret_seeds`: with an empty `worlds` slice it returns at once: `back_button_command` 7 (the
  value cs 451 sets first, not a point), `ids` empty, `change_point` None. No point is made, not even the back button's
  (vanilla makes it at cs 455 before the crash), no link changes, the current point is not moved.
- Vanilla: `UIWorldCreationAdvancedSecretSeedsList.cs` 458 `array[0, array.GetLength(1) - 1]` on a grid of zero rows throws
  IndexOutOfRangeException (the grid from `CreateUILinkPointGrid` at cs 457 has no rows).
- The doc comment carries the `VANILLA DIFFERENCE (user decision 2026-12-17)` note with the C# lines.
- Test: `secret_seeds_list_with_no_world_throws_as_c_sharp_does` is replaced by `secret_seeds_list_with_no_world_is_a_no_op`:
  the output is the back command with no ids and no change, and every point's links are the same before and after (the store
  is the 100-point fixture, so the test compares all of them).
- The other panics are unchanged: the advanced creation grid (`last_row_first_column` with no options), the empty world
  creation group, the list id outside the list, the creative grid, the missing point, and the grid-scroll `Up` of -1.

**Fix 2: profile file written at every settings save (close-out answer 3, "match vanilla")**
- `controls_glue.rs::save_settings(profiles, state, config_saved)`: returns false with no write when `config_saved` is false;
  otherwise calls `profiles.save()` on every call, whether or not a change is pending (Main.cs 4300-4308: `if
  (Configuration.Save()) return PlayerInput.Save();`). `profile_changed` is cleared when the write succeeds; nothing decides
  the write by it any more.
- `mark_profile_dirty`: REMOVED (no caller outside its own test; the flag is set by the controls outs and the rebinding
  capture, both kept). Its only caller was the test, which is rewritten.
- The module doc (`controls_glue.rs` 13-15) and the `save_settings` doc are updated (they described the old timing).
  `input_state.rs` `profile_changed` doc now names `save_settings` (it named a function that does not exist).
- Vanilla's `PlayerInput.Save` clears its own table and writes the whole file (`Main.InputProfiles.Clear()`, then Put); the
  port's `InputProfiles::save` does the same (`file.clear()`), so a hand edit is overwritten by both, as the close-out decided.

**Tests (controls_glue)**
- `save_point_writes_the_file_on_every_call_even_with_nothing_pending` (new): with nothing pending, the file is replaced with
  `{}` and two save points each rewrite the file with the same bytes as the saved one.
- `save_point_round_trip_is_byte_equal_to_the_loaded_file` (new): save, `load()`, save again: the bytes equal the first file.
- `save_point_writes_nothing_when_config_did_not_save_and_keeps_the_change_pending` (new, replaces
  `save_point_writes_only_when_config_saved_and_a_write_is_pending`): with `config_saved` false the file stays `{}` and the
  change stays pending; the next save with config saved writes the change and clears the flag.
- All temp folders are under `std::env::temp_dir()` (the test fixture's `trs_input_9d1_glue_<pid>_<name>`), removed on drop.
  The real `input profiles.json` is never touched.

**Not run**
- No probe, no oracle, no sweep, no game, no play test. The T4 profile probe (run B) that checked the save bytes before this
  change still stands for the bytes; the every-save write is not re-probed (owed with the final probe pass, as 9f2's check).
- The C# `SaveSettings` call sites are not wired in Rust yet (10a): the nine sites listed in 9f2 gap 1.

**Gaps and open questions**
1. `save_settings` is still a pure function over `InputProfiles` and `InputState`: the caller must pass `config_saved` from the
   `config.json` write (10a). A caller that forgets the call leaves the file unwritten, as before.
2. Vanilla's `SaveSettings` also runs `PlayerInput.Save()` on every call, which rewrites the file even when unchanged: the port
   now does the same, so a file hand-edited while the game runs is replaced at the next save (vanilla behaviour, announced in
   the close-out answer; the user's PLAYTEST_9 check E1 should now expect the file to be rewritten at each save).
3. Mod-trigger and mod-page rules (9f2) are unchanged.

**Vanilla differences from this sub-step:** (a) the empty secret seeds list is a no-op (new, user decision 2026-12-17);
(b) the save timing of `input profiles.json` now matches vanilla (the 9f2 difference "written only when pending" is removed,
not added).

**Handoff**
- 10a: call `save_settings(profiles, state, config_saved)` at each of the nine `SaveSettings` sites, after the `config.json`
  write result is known. Nothing else writes the profile file.
- The secret seeds list with no seeds: the caller gets no points on that page; the navigator keeps its current point.

## Probe pass E3 status (2026-12-17)

Scope: the owed producer dumps at UI scales 1.0, 1.5 and 2.0 (vanilla draw against the Rust `stored(ui_scale)` values). Code
commit 5c64325 (explicit paths: `csharp/spike/headless/LinkPointScaleProbe.cs`, `tools/build-linkpoint-probe.sh`,
`rust/crates/trs_ui/src/loadout_buttons.rs`). This status is the second commit. Scratch only: the probe built from the real
`host/`, `csharp/` and `tools/` sources into `reports/linkpoint-probe/` (gitignored), run from a scratch copy of the Mono run
folder (`scratchpad/e3run`, exe and launcher renamed to `LinkPointScaleProbe`). No real saves, sandbox or `input profiles.json`.
`pgrep` clean after the run.

**What was done.** The probe (`LinkPointScaleProbe.cs`, entry `LinkPointScaleProbeProgram.Main`) runs the vanilla producer
`Main.DrawLoadoutButtons(100, true, true)` (Main.cs 42829-42886) with the inputs of the Rust test `input()` (screen 1152, inventory
top 100, inventory scale 0.85, loadout 0, mouse at 0,0). The recorder: the points 312-314 are cleared before the draw and read
after it (`Points[id].Position`, which `SetPosition` writes as `Position * Main.UIScale`, UILinkPointNavigator.cs 477-479). The
UI scale is set through the private `_uiScaleUsed`, not the public setter (the setter clamps to `UIScaleMax`, which is 1 in this
offscreen run, so the public setter cannot give 1.5 or 2.0 here). The effective scale is printed on each block. The Rust side is
the ignored test `write_linkpoint_dump` (`TRS_LINKPOINT_DUMP=<file>`), which prints the same `[lp]` lines from `stored(s)`.

**Results**

| Producer | Scales compared | Matched | Fixed | Residual |
|---|---|---|---|---|
| Loadout buttons 312-314 (9c4d part A) | 1.0, 1.5, 2.0 | 9 of 9 lines (3 points x 3 scales) | fixture size (below) | none for the points; the draw frames were wrong with the fixture |
| Page icons 305-307, emote 309, bestiary 310, defense 1557, PvP 1550+, EquipPage buffs 9000+, advisor 1570, stack 301, sort 302, info icons 1558+, builder toggles 6000+, side icons, slot points (9c4c, 9c4c2, 9c4d B-H) | not run | 0 | 0 | not run (see Not done) |
| Reforge 304, crafting slots 20000+/toggles, hair 2600-2605 (9c5, 9c5b) | not run | 0 | 0 | not run |
| NPC chat 2500+, options 2900+/2930+ and the Shortcuts writes, menu tail positions, point 2000 (9c6, 9c6b, 9c6c) | not run | 0 | 0 | not run |

Vanilla dump, the three blocks (the same values for each point, ui = scale, as stored):
- scale 1: 312 (1128,116), 313 (1128,152), 314 (1128,188)
- scale 1.5: 312 (1692,174), 313 (1692,228), 314 (1692,282)
- scale 2: 312 (2256,232), 313 (2256,304), 314 (2256,376)

Rust dump (`loadout.rust.dump`, the same nine lines) equal to the vanilla lines: `diff` exit 0.

**Real texture sizes (read from `Content/Images/*.xnb` of the Steam install, Texture2D header through `trs_assets`; scratch tool
`scratchpad/e3sizes`).** The loadout fixture (96 x 96) was wrong: the real `Images/Extra_259` is **114 x 102** (frame 38 x 34,
not 32 x 32). Fixed in `loadout_buttons.rs` (`LOADOUT_TEXTURES`), and the frame rectangles, origins and hover frames of the tests
follow (`Frame(3,3)` of the real sheet, origin 19,17). The link positions do not depend on the sheet (they are the 32 x 32 button
centres), so they were right before too; the draw source rectangles were not.

Other real sizes that matter to the producers in scope (the file names in the Rust fixtures differ from the real ones where marked):
Extra_211 104x24 (fixture matches), Extra_304 14x14, Extra_305 116x36, Extra_306 24x24, Extra_307 60x60, Extra_309 24x24,
Extra_310 52x52, Extra_311 52x52, Extra_312 52x52, Extra_301 130x988, Extra_302 130x988, Extra_303 60x108, Extra_299 96x96,
Extra_58 156x96, Extra_182 330x38, UI/InfoIcon_0..12 14x14, **UI/InfoIcon_13 18x18**, UI/BlockReplace_0 72x22 (matches),
UI/BuilderIcons 160x32 (matches), UI/Reforge_0/1 30x30, UI/ChestStack_0-3 32x30, UI/Sort_0/1 30x30, UI/Emotes 64x32,
UI/PVP_0 76x266, UI/PVP_1 108x18, UI/PVP_2 20x20, UI/Bestiary/Icon_Locked 24x34, UI/Bestiary/Button_Back and _Forward 28x28,
UI/Bestiary/Button_Search 22x22, UI/Bestiary/Button_Sorting and _Filtering 114x28, UI/Settings_Inputs 136x68, Buff_1..15 32x32
(matches), Inventory_Back* 52x52, Coin_0 **12x112**, Coin_1 12x128, Coin_2 12x144, Coin_3 14x144, UI/Glyphs_0 700x84,
UI/UI_quickicon1 6x16, HairStyleBack 534x198, Hue and ColorBar 178x16, ColorSlider 11x25, UI/Radial 112x112, Lock_0/1 50x22.
Missing in the content (no file): RecUp/RecDown/RecLeft/RecRight exist only as `Images/RecUp` (16x16), Map/Marker, Map/Arrow,
Map/Pings (the `Images/Map/` names are not in this install's Images folder under that path), Extra_316 and above, InfoIcon_14,
Buff_0.

**Fixture gaps found (not fixed here; each needs its producer's draw and its test checked against the real size):** the trs_ui
literal `add(...)` sizes that differ from the real files: `Coin_0` 64x512 (inworld.rs; real 12x112), `ColorBar` 200x8 and 8x8
(real 178x16), `Inventory_Back13` 32x32 and 40x40 (mouse_over.rs, dresser_window*.rs; real 52x52), `UI/Achievement_Borders` 40x40
(real 72x72), `UI/Achievement_Categories` 128x64 (real 136x68), `UI/Achievements` 528x528 (real 1054x1186), `UI/Bestiary/Icon_Locked`
16x16 (real 24x34), `UI/CharCreation/Separator1` 8x2 (real 6x4), `UI/DisplaySlots_10` 30x30 (real 32x32), `UI/Glyphs_0` 1x1 (real
700x84), `UI/PanelBackground` and `PanelBorder` 16x16 (real 28x28), `UI/Scrollbar` 20x20 and 20x100 (real 20x16), `UI/ScrollbarInner`
6x6 and 20x20 (real 20x16), `UI/WorldCreation/IconSizeSmall` 30x30 (real 32x32). The InfoIcon fixture (14x14) matches all of them
except `InfoIcon_13` (18x18): the 9c4d info-icon producer (1558+) must use the real size for icon 13. Several of these are used by
the producers in scope only through hit boxes (the scale-dependent link positions), so each one needs its own check.

**Not done (the rest of the owed pass).** Only the loadout producer was run. Each other producer needs its own vanilla draw case
(its private draw method, the inputs of its Rust test, the same recorder), and the Rust side must be checked against the real
sizes above. The cases in the list above (page icons, emote, bestiary, defense, PvP, buffs, advisor, stack/sort, info icons, builder
toggles, side icons, slot points, reforge, crafting, hair, NPC chat, options, Shortcuts writes, menu tail, point 2000) are open.
The in-game draw with the inventory open would cover several at once, but it needs the full inventory state and was not set up.

**Limits.** The probe bypasses `UIScaleMax` (the clamp is a window-size rule of the public setter, not of the producer), so the
1.5 and 2.0 values come from the stored formula with the scale the draw sees, not from a real window of that size. The window
run (`UIScaleMax` above 2) is the user's visual check.

**Commands** (scratch `scratchpad/e3run`): `tools/build-linkpoint-probe.sh` (csc exit 0, 0 errors, 715 warnings, all pre-existing);
run: `SDL_VIDEODRIVER=offscreen SDL_AUDIODRIVER=dummy MONO_IOMAP=all timeout 180 ./LinkPointScaleProbe` (rc 0, `[draw-probe] done`).
Rust: `cargo test --release --lib -p trs_ui -- loadout` (13 passed, 1 ignored); `TRS_LINKPOINT_DUMP=<file> cargo test --release --lib
-p trs_ui -- --ignored write_linkpoint_dump`. `cargo build --release --workspace` was not run in this pass (the change is trs_ui
tests and one probe file).

**Handoff:** the loadout producer is equal at three scales and its fixture is the real size. Next: one probe case per remaining
producer, starting with the info icons (InfoIcon_13 18x18) and the Coin_0 and ColorBar fixtures, which the 9c4d producers use.

## Kind 23 status (2026-12-17)

Code commit e272fae (explicit paths; 16 files). This status: a second commit. Scope: the hover clear of `newAndShiny` (user answer 2
of "Answers on the step 9 close-out questions"; plan 71 `## 9e follow-ups status`, gap 1). Compile and unit tests only: no probe, no
battery, no live driver, no game run, no hash check, no snapshot change, no input bit, no new dependency.

**Where the flag lives.** `newAndShiny` is an item field (`item_record.rs`, `ItemRecord::new_and_shiny`). The sim clears it natively in
`u56_slot.rs` and `shop_buy.rs` (the item-row writes). Entry 917 gets NO item rows (`player_item_rows`: entries from
`PLAYER_ENTRY_FIRST_ABI35` get none unless they are kill-me entries), so a native write would need an item-table ABI change for this
entry. That is a stop condition, so the write is the plain C# executor of CALL 866 op 23, the same shape as ops 20-22 (decision: the
user's answer named a C# executor). No snapshot field, no input bit.

**Layout and ABI rows (for VALIDATION_RULES; not edited here)**

| item | value | where |
|---|---|---|
| command kind CLEAR_NEW_AND_SHINY | 23 (`PLAYER_LOCAL_CMD_CLEAR_NEW_AND_SHINY`) | `player.rs` |
| entry | 917 (`PLAYER_ENTRY_CLEAR_NEW_AND_SHINY`), unit 57 (inside 912..927), item rows 0 | `player.rs`, `clear_new_cmd::admits` |
| CALL 866 op | 23 (`SLOT_FX_CLEAR_NEW_AND_SHINY`); i2 context, i3 slot | `player.rs`, `PlayerSlotCalls.cs` `SlotCall.ClearNewAndShiny` |
| `PLAYER_UNIT_COUNT` / `PLAYER_ENTRY_SLOTS` | 58 / 928, not raised | `player.rs` |
| record `ints` | `[0]` context (0 or 2), `[1]` slot (0..=57), `[2]` facts word: bit 0 `pending` (`LocalPlayerHasPendingInventoryActions`), bits 1..=30 reserved (a negative word or a reserved bit is malformed) | `player/clear_new_cmd.rs` (`ClearWord`) |
| verdicts, in order | `Malformed`, `Multiplayer` (netMode != 0), `NotLocal`, `Pending`, `Clear` (yields op 23) | `clear_new_cmd::clear_verdict` |
| UI registry row | `("CLEAR_NEW_AND_SHINY", 23, [trs_client/src/click_router.rs "pub fn route_slot"], RecordBuilt)` | `trs_ui/src/ui_commands.rs` |
| sender | `senders::clear_new_record(context, slot, pending)` | `trs_client/src/senders.rs` |
| router | `RouteInput`'s slot facts `SlotFacts.new_and_shiny`; `ClickRouter.clear_sent: Option<(context, slot)>` | `trs_client/src/click_router.rs` |

Snapshot: unchanged (v59). Input bits: unchanged. `PlayerSlotCalls.cs` gained op 23 only (the executor checks: the local player,
netMode 0, context 0 or 2, slot 0..57, no pending action, then `p.inventory[slot].newAndShiny = false`; returns true).

**Router rule (`ClickRouter::route_slot`).** After the pending return and before every branch (vanilla's order: pending return, then the
`newAndShiny` write, then the branches): with the flag set and the key `(context, slot)` not equal to `clear_sent`, push one kind 23 record
and set `clear_sent`. With the flag clear and the key equal to `clear_sent`, forget the key (the next snapshot shows the clear, so a later
hover of a new item in that slot sends again). A pending tick pushes nothing and changes no key (vanilla returns first). Contexts other
than 0 and 2 push nothing (the router routes only the owner's inventory). The client never reads the flag from the sim alone: it reads
`new_and_shiny` from the owner's inventory row (the snapshot item record), which is the flag the caller fills into `SlotFacts`. No caller
exists yet (see gaps).

**Files**
- `rust/crates/terraria_rs/src/player/clear_new_cmd.rs` (new): `ClearWord`, `ClearFacts`, `ClearVerdict`, `clear_verdict`,
  `clear_record`, `clear_call`, `start`, `drive`, `advance`, `admits`; `LAST_SLOT` 57, `P_CLEAR_NEW_AFTER` 1; 8 unit tests.
- `rust/crates/terraria_rs/src/player.rs`: the entry 917, op 23 and kind 23 constants, `pub mod clear_new_cmd`, `admits` and the advance
  dispatch (unit 57).
- Not-wired asserts moved from 917 to 918 in the other kind files and `u56_slot.rs` (the 912..916 kinds' tests).
- `rust/crates/trs_ui/src/ui_commands.rs`: row 23 and the registry count tests (24 kinds; 0..=23).
- `rust/crates/trs_client/src/senders.rs`: `clear_new_record` and one test (`kind_23_record_is_context_slot_and_the_facts_word`).
- `rust/crates/trs_client/src/click_router.rs`: `SlotFacts.new_and_shiny`, `ClickRouter.clear_sent`, the hover rule, 6 router tests.
- `csharp/common/PortDiag/PlayerSlotCalls.cs`: `SlotCall.ClearNewAndShiny` (23) and its case. Hand-written, so no rewriter. `server/` and
  `host/` are not hand-edited; `tools/build-server.sh` and `tools/build-host.sh` compile `csharp/common` directly.

**Tests (all run, all pass)**
- `cargo build --release --workspace`: finished, 0 errors.
- `timeout 100 cargo test --release --lib -p terraria_rs`: 1966 passed, 0 failed (the 8 `clear_new` tests included).
- `timeout 100 cargo test --release --lib -p trs_client`: 165 passed, 0 failed.
- `timeout 100 cargo test --release --lib -p trs_ui`: 1262 passed, 0 failed, 1 ignored (pre-existing).
- `tools/build-server.sh`: `csc exit=0 errors=0 warnings=710`. `tools/build-host.sh`: `csc exit=0 errors=0 warnings=715` (same warning counts as before).
- Covered: the word round trip and reserved bits; kind 23 is entry 917 and op 23, unit 57, no item rows, `has_command`; the verdict order;
  the layout of op 23; the entry through `run_item_entry` (yields op 23 then DONE; declines for multiplayer, pending, another player and a
  context outside 0 and 2). Router: one record per hover while the flag is set; no record without the flag; reset when the flag is seen
  clear, so a new flag in the same slot sends again; another hovered slot gets its own record; pending and other contexts send nothing;
  the clear comes before the click records of its tick. Sender: the record's ints and the word round trip.

**What was NOT run:** no probes, no batteries, no live driver, no game, no hash checks, no oracle run (compile and unit tests only, per the
brief). The managed clear is not exercised against a live managed `Item`.

**Gaps and differences**
1. **Kind-to-entry routing is not built.** No source maps a command record to an entry (kinds 13-22 have the same gap): the live driver
   that runs records is a later sub-step. Kind 23 runs as entry 917 only when that driver exists.
2. **The router has no caller yet.** The sparkle stays visible in the game until the live click driver calls `route_slot` with the slot
   facts. So this is a planned fix, not a live one.
3. **Contexts 3, 4, 32 and others are not cleared.** Chests, the bank, armour, dyes and the other arrays also run vanilla's
   `newAndShiny = false`. The router routes only contexts 0 and 2 and the sim record declines other contexts (malformed). The
   sparkle on those slots stays. A difference (visible: "new" sparkle in those slots); to decide with the user.
4. **Multiplayer declines.** Kinds 16-22 decline in netMode != 0 (decision 113); kind 23 does the same. In multiplayer the sparkle stays.
   The clear is local item state in vanilla too, so this is a second difference to decide (or the rule could be relaxed for kind 23).
5. **Item-row copy.** The managed `Item` is written, and the sim's inventory rows are expected to be repacked from managed state by the host
   on the next command with rows (the host repacks after each command, as for the other managed-write ops). Not verified in a live run.
6. **Hover end.** `clear_sent` is not reset when the mouse leaves every slot (the router is not called off the slots). The key stays until
   the next routed tick, so a return to the same slot with the flag still set in a stale snapshot does not send twice. Only the sent-once
   rule depends on it; it does not change what the sim clears.

**Vanilla differences:** gaps 2-4 above (the sparkle stays where the record is not sent or the sim declines); nothing else changes. The
clear itself, where it runs, is vanilla's write.

**Open questions:** (a) gap 3: clear the sparkle in chests, the bank and the other arrays too (a larger record: contexts 3, 4, 32 would
need the chest store and the other arrays in the executor)? (b) gap 4: should kind 23 decline in multiplayer like 16-22, or run (the write
is local)? (c) the ABI row for entry 917 and op 23 needs the user's note in VALIDATION_RULES (no snapshot change; a new CALL op 23 in the
plain-executor shape of ops 20-22).

**Handoff:** kind 23 is built compile-and-unit-tested (e272fae + this section). Next for the input sub-steps: the live click driver maps the
records to entries (kind to entry 917) and calls `route_slot` with the owner's slot facts (`new_and_shiny` from the inventory row), and the
user decides gaps 3-4 before the live check.

## Probe pass E2 status (2026-12-17)

Scope: the owed behaviour dumps of 9a7 (lock-on), 9a8 (radials and hotbar) and 9d1 (rebinding), run on scratch copies
(vanilla side: the host sources read only, no rewriter applied; nothing written to the real saves, the sandbox or the real
`input profiles.json`). Code commit df1c23d (explicit paths; this status is the second commit). No snapshot, no input bit, no
CALL op, no command kind, no new dependency. The `Vector2.Normalize` question of 9a7 gap 3 is settled by measurement (below).

**Files (new)**
- `csharp/spike/headless/ProbeE2.cs`: the vanilla probe, entry `Terraria.PortDiag.ProbeE2Program`, mode by `PROBE_E2`:
  `lockon` (default), `normalize`, `rebind`. Uses the game's own `LockOnHelper`, `Vector2.Normalize` and `PlayerInput` code;
  only the world is a fixture (see below).
- `tools/build-probe-e2.sh`: the `build-input-probe.sh` pattern with the entry and file changed; output `$PROBE_E2_OUT` or
  `reports/probe-e2` (gitignored). Build: `csc exit=0 errors=0`.
- `rust/crates/trs_input/src/probe_e2.rs` (`#[cfg(test)]`, ignored tests): `write_probe_e2_dumps` (writes `lockon.rust.dump`,
  `normalize_recip.rust.dump`, `normalize_div.rust.dump`) and `write_probe_e2_rebind` (writes `rebind.rust.dump` and
  `rebind.rust.json`), both into `$TRS_INPUT_DUMP_DIR`.
- `rust/crates/trs_input/src/lock_on.rs`: `pub(crate) fn lifetimes()` (read-only accessor for the probe). `lib.rs`: the
  `#[cfg(test)] mod probe_e2;` line.

**Recipe (scratch only; the run folder links the runtime except `Terraria.exe`, as probe run A did)**
- Build: `PROBE_E2_OUT=<scratch>/build tools/build-probe-e2.sh`.
- Run: a run folder with the runtime linked, `Terraria.bin.x86_64` copied as `ProbeE2.bin.x86_64`, the exe copied as
  `ProbeE2.exe` (the renamed launcher is needed; with `Terraria.exe` the game's own entry runs, see probe run A gap 4), env
  `SDL_VIDEODRIVER=offscreen SDL_AUDIODRIVER=dummy MONO_IOMAP=all PROBE_E2=<mode>`, `timeout 100`. Output: `run.out`
  (the `tick=`, `NORM` and `R` lines).
- Rust: `TRS_INPUT_DUMP_DIR=<dir> cargo test --release --lib -p trs_input -- --ignored write_probe_e2` (both writers).
- Compare: `python3 tools/input-check.py <dir>/lockon.rust.dump <vanilla tick lines>` (lock-on); `diff` for the `NORM` and `R`
  lines; `cmp` for the saved file.

**Results**

| Check | Compared | Matched | Fixed (commits) | Residual |
|---|---|---|---|---|
| (a) lock-on targets, `_canLockOn`, `_pickedTarget`, `_targets`, the aimed NPC, the predicted position, the mouse override (SetUP/SetDOWN), the lifetimes and the three/closest targets | 27 cases (3 layouts A/B/C x 3 player positions x 3 modes), 10 steps each: 270 ticks, 4,050 field values (`input-check.py`) | all 270 ticks equal (`exit 0`) | none needed | the Draw values (plate and cursor): not compared; vanilla `LockOnHelper.Draw` takes a `SpriteBatch` and `TextureAssets.LockOnCursor`, which need a device. Owed with the 8a draw recorder. |
| (a) collision | the empty world only (air in `Main.tile` 0..255 x 0..95; the Rust env returns `can_hit` and `can_hit_line` true) | equal (the empty-world result is true in vanilla on every step) | none | the wall case: the Rust tile collision (`terraria_rs::tile_grid::can_hit`) is `pub(crate)`, not reachable from `trs_input`; not run. |
| (a) gap 1 (the NullReferenceException at `LockOnHelper.cs` 168) | exc= on every step | none thrown in the 270 ticks (`exc=0`) | none | the path is not reached by these layouts; the "don't crash" decision stands and is untested by this run. |
| (a) lighting | the light engine is a white fixture on both sides (`Lighting._activeEngine` by reflection; Rust `sub_light` = 1,1,1) | equal | none | the real lighting read is not exercised. |
| (b) `Vector2.Normalize` (9a7 gap 3) | 20,000 LCG vectors (single precision, components in [-2000, 2000)) plus 4 specials (zero, (3,4), (0,-1), (1e-20,0)), `normalize=` and `safe=` bit patterns | the reciprocal form (`lock_on.rs` `vnorm`, the length as `1f / sqrt` and multiplied in) equals vanilla on every line, including the NaN bits of the zero case (`RECIP-IDENTICAL`); the plain division form differs on 9,388 of 20,004 lines | none | none. Gap 3 is closed: the port's form is the measured one. |
| (c) rebinding session: listen, press, conflict, Escape, reset of the Keyboard group, profile switch with a bind, two deadzone sliders, two toggles, Save, Load | 14 stages; 14,508 `R` lines (every binding of every profile in five modes, the selection, the listen state, the navigator lock, `Main.blockKey`, the float and bool fields) | all 14,508 lines equal (`diff` empty); the saved file byte-equal (25,948 bytes, `cmp`); the reload dump equal | none | `ControlsValues` (the `controls_glue` struct) is not dumped; the `FIELD` lines cover the slider fields it reads. The Escape cancel is probed as `ListenFor(null, mode)` (vanilla's Escape-to-cancel is a UI-side path, not `PlayerInput`); the chroma painter and engine are installed without a device (`Main.Chroma` and `Main.ChromaPainter` are set by the probe, as `Main.cs` 10809 does). |
| (d) radials and hotbar (9a8): per tick `selectedItem` over keys 1-0, plus and minus, wheel steps with the radial hold time, the radial opacities (`SelectionRadial` dpad4, circular, quick) | NOT RUN | - | - | see below |

Counts: `cargo test --release --lib -p trs_input` (bounded): 749 passed, 0 failed, 6 ignored (the tree includes other agents'
uncommitted work; the ignored probe writers pass with `TRS_INPUT_DUMP_DIR` set). Build: `cargo test --no-run` clean for
`trs_input`.

**Why (d) is not run**
- The vanilla hotbar block is inside `Player.Update(int)` (pristine `Player.cs` 24542; the key block 25280-25369, the
  radial updates 25327-25334, the `Select` at 25368, the scroll gate 25370-25404, `HandleHotbarControls` 32072-32102). It
  cannot be called alone, so the probe would have to run the whole player update headless (`Player.Update(0)` on a fresh
  `Player` with the tile fixture), which has not been attempted; a first attempt is the next step, not this pass.
- The Rust side has no `selectedItem`: `SelectedItemState` (Player.cs 399-552) is not ported (9a8 gap 1). The Rust
  `hotbar_keys_and_radials` returns the `Select` argument only, so a `selectedItem` comparison can only be made once the
  state machine exists (or as a comparison of the `Select` calls, which the vanilla probe cannot print without a hook).
- The radial opacity steps are in the ItemSlot draw code (ItemSlot.cs 3830 and 3867); they are not callable headless.
- So no radial or hotbar dump exists, and the 9a8 check stays open. Nothing in (d) was compared or fixed.

**Vanilla differences found:** none. No fix was needed; no C# or Rust behaviour changed.

**Open points**
1. (d) above: decide whether to port `SelectedItemState` (9a8 gap 1) before the radial dump, or to run the full
   `Player.Update(0)` headless first (the probe would need a world-less player fixture and may throw in unrelated code).
2. The Draw values of lock-on (needs a device or the 8a draw recorder), the wall collision case (needs `can_hit` exposed from
   `terraria_rs::tile_grid`), and `ControlsValues` in the rebinding check: owed; not blockers for the rest.
3. The vanilla probe's saved copy is taken from `save/input profiles.json` in the run folder (`INPUT_PROFILE_OUT` is not
   read by the run script used; the file is the same bytes).

**Handoff:** lock-on (except Draw and the wall case), `Vector2.Normalize` and the rebinding session are equal to vanilla on this
fixture set; 9a7 gap 3 is closed. The radial and hotbar check (9a8) is the one still owed in this pass.

## Probe pass E3b status (2026-12-17)

Scope: group 1 of the owed producer dumps at UI scales 1.0, 1.5 and 2.0 (vanilla draw against the Rust `stored(ui_scale)`).
Code commit f51bcfa (explicit paths: `csharp/spike/headless/LinkPointScaleProbe2.cs`, `tools/build-linkpoint-probe2.sh`,
`rust/crates/trs_ui/src/inventory_icons.rs`); this status is the second commit. Scratch only: the probe built from the real
`host/`, `csharp/` and `tools/` sources into `reports/linkpoint-probe2/` (gitignored) and ran from a scratch copy of the Mono run
folder (`scratchpad/e3run2`, launcher and exe renamed to `LinkPointScaleProbe2`). No real saves, sandbox or `input profiles.json`.
The run exited rc 0 (`[draw-probe] done` path, no exception); no processes left by this pass.

**What was done.** The probe (`LinkPointScaleProbe2.cs`, entry `LinkPointScaleProbe2Program.Main`, the same recorder as E3: points
cleared to a NaN sentinel before the draws and read after, `Position * UIScale` as SetPosition stores it) runs the vanilla private
statics in this order: `DrawDefenseCounter(1000, 100)`, `DrawEmoteBubblesButton(0, 0)`, `DrawBestiaryIcon(0, 0)`,
`DrawPageIcons(100)`, and `DrawPVPIcons()` with `netMode = 1` (ShouldPVPDraw, so the team row draws too). Inputs are those of the
Rust tests (screen 1152, inventory scale 0.85, defence 20 classic, mouse (0, 0), nothing carried, page 0, not hostile, team 0,
no chest, no edit). The texture table is loaded with `AssetInitializer.LoadTextures` (mode 1) as DrawRecordProbe does; it stops
with a NullReferenceException at its minimap step after every texture assignment (the same expected stop; printed as
`[lp2] LoadTextures stopped`). The UI scale is set through the private `_uiScaleUsed` (the public setter clamps to UIScaleMax,
which is 1 in this offscreen run). The Rust side is the ignored test `write_group1_linkpoint_dump` (`TRS_LINKPOINT_DUMP2=<file>`),
which writes the same 39 lines in the same canonical id order (1557, 309, 310, 305, 306, 307, 1550-1556; `unset` if not set).

**Results**

| Producer | Scales compared | Matched | Fixed | Residual |
|---|---|---|---|---|
| Defense counter 1557 (DrawDefenseCounter) | 1.0, 1.5, 2.0 | 3 of 3 | fixture Extra_58 48x32 -> real 156x96 (frame 52x48, was 16x16) | none for the link; draw src/origin follow the real frames (tests updated) |
| Emote bubbles 309 (DrawEmoteBubblesButton) | 1.0, 1.5, 2.0 | 3 of 3 | fixture UI/Emotes 60x30 -> 64x32 (frame src 30x30 with origin 15, was 28x28) | none |
| Bestiary 310 (DrawBestiaryIcon) | 1.0, 1.5, 2.0 | 3 of 3 | fixture UI/Bestiary 60x30 -> 64x30 (src 30x28, not tested directly; computed by frame()) | none |
| Page icons 305-307 (DrawPageIcons) | 1.0, 1.5, 2.0 | 9 of 9 | fixtures DisplaySlots_0-10 30x30 -> the real sizes (26-32 px); link = pos + Size * 0.75 | page 2/1/3 with EquipPage 1-3 use other sheets of the same size pairs ([3]=[2], [5]=[4], [10]=[8] in size), so the links are the same; not dumped separately |
| PvP icon 1550 (DrawPVPIcons) | 1.0, 1.5, 2.0 | 3 of 3 | fixture PVP_0 28x70 -> 76x266 (frame 38x38, was 14x10) | none |
| Team icons 1551-1556 (DrawPVPIcons, team row) | 1.0, 1.5, 2.0 | 18 of 18 | fixture PVP_1 84x14 -> 108x18 (frame 18x18, narrowed to 16x18 after each test) | none; hover quirk test re-derived (the narrowed box ends at x 961) |

Vanilla dump: `scratchpad/e3-group1-vanilla.txt` (39 lines: scale 1 -> 1557 at (893.05, 136.2), 309 (549, 293), 310 (513, 293), 305 (1093, 119.5),
306 (1040.5, 118), 307 (1000, 124), 1550 (953.5, 207.5), 1551-1556 (937/957, 252.5/272.5/292.5)). Rust dump:
`scratchpad/e3-group1-rust.txt`. Compared as float32 values (Mono's `R` float format prints 9 digits, e.g. 204.299988 for the same
float that Rust prints as 204.29999): 39 of 39 lines equal, 0 differences. Before the fixture fix the Rust dump differed on the
defense, emote, page and PvP lines (the link positions depended on the fixture sizes).

Real texture sizes used: `scratchpad/e3sizes/sizes.txt` (470 entries, the E3 size tool; `Extra_58` 156x96, `UI/Emotes` 64x32,
`UI/Bestiary` 64x30, `UI/PVP_0` 76x266, `UI/PVP_1` 108x18, `UI/PVP_2` 20x20, `UI/DisplaySlots_0..10` 26x26, 26x26, 28x26, 28x26,
22x24, 22x24, 32x30, 26x28, 32x32, 32x32, 32x32, `Inventory_Back` 52x52).

**Tests.** `cargo test --release --lib -p trs_ui -- inventory_icons`: 24 passed, 1 ignored (the dump). The whole trs_ui lib suite:
1262 passed, 3 ignored. Test expectations were re-derived from the real sizes (the page icon links, the defense frame and ring
sources, the emote and PvP sources and links, the team links, the team hit box quirk: x 961 is outside, 960 is inside).

**Not run (group 1, still open).** These producers are not standalone private statics and need the inventory's full draw state,
or a second probe case with their own inputs. Nothing was run for them in this pass:
- Buffs 9000+ (EquipPage 2, `DrawInventory`, Main.cs 42225) and advisor 1570 (42308): inside `DrawInventory` (41888).
- Stack-to-chests 301 (42733) and sort 302 (42770): inside `DrawInventory`.
- Info icons 1558+ (`DrawInfoAccs`, 48301): an instance method of 47791 with a large state. The fixture is already the real
  size: `crates/trs_ui/tests/inworld2.rs` registers `InfoIcon_0..12` 14x14 and `InfoIcon_13` 18x18 (the Rust producer takes
  `icon.size`, inworld.rs 3069), so the 18x18 check is in place, but the link values are not dumped yet.
- Builder toggles 6000+ (`DrawBlockReplacementIcon` 43420, `DrawTorchBiomeSwapIcon` 43460, instance methods that can be invoked
  like the defense one, plus Main.cs 48663 in `DrawBuilderAccToggles`): feasible next, the Rust fixtures BlockReplace_0 72x22 and
  BuilderIcons 160x32 already match the real sizes (E3 list).
- Side icons and slot points (ItemSlot.cs 2780, slot ids): not in this pass.

**Limits.** The probe bypasses `UIScaleMax` as E3 did. The dump covers the link points only (the draw source rectangles and
hover results are checked by the Rust tests, now with the real sizes, not against vanilla). The team row uses netMode 1 in the
probe (the session state the icons need); the `netMode` value is restored after each run.

**Commands** (scratch `scratchpad/e3run2`): `tools/build-linkpoint-probe2.sh` (csc exit 0, 0 errors, 715 warnings, all
pre-existing); run: `SDL_VIDEODRIVER=offscreen SDL_AUDIODRIVER=dummy MONO_IOMAP=all timeout 180 ./LinkPointScaleProbe2` (rc 0).
Rust: `TRS_LINKPOINT_DUMP2=<file> cargo test --release --lib -p trs_ui -- --ignored write_group1_linkpoint_dump`. The
`cargo build --release --workspace` was not run in this pass (trs_ui tests and one probe file changed).

**Handoff:** group 1 is equal at three scales for defense 1557, emote 309, bestiary 310, page icons 305-307 and PvP 1550-1556
(39 of 39 lines), with the fixtures at the real sizes. Still owed from group 1: the builder toggles 6000+ (next probe case, the
two instance draws), buffs 9000+, advisor 1570, stack 301, sort 302 (inside `DrawInventory`; they need the inventory state),
info icons 1558+ (`DrawInfoAccs`), side icons and slot points.

## Probe pass E3c status (2026-12-17)

Scope: group 2 of the owed producer dumps (the split of pass E3), at UI scales 1.0, 1.5 and 2.0, vanilla draw against the Rust
`stored(scale)` values. Code commit 5e08c79 (explicit paths: `csharp/spike/headless/LinkPointScaleProbe3.cs`,
`tools/build-linkpoint-probe3.sh`, `rust/crates/trs_ui/src/crafting_pips.rs`, `rust/crates/trs_ui/src/ingame_options_e.rs`). This
status is the second commit. Scratch only: the probe built from the real `host/`, `csharp/` and `tools/` sources into
`reports/linkpoint-probe3/` (gitignored), run from `scratchpad/e3run3` (a copy of the Mono run folder). No real saves, sandbox or
`input profiles.json`. The probe process exited (rc 0); no leftover processes of this run.

**Results**

| Producer | Scales | Matched | Fixed | Residual |
|---|---|---|---|---|
| Crafting toggles 11001 (`CraftingUI.DrawGridToggle`) and 11003 (`DrawCraftFromNearbyChestsToggle`) | 1.0, 1.5, 2.0 | 6 of 6 lines | none | none |
| Ingame options tabs 2900-2907, right rows 2930-2941, Shortcuts INGAMEOPTIONS_BUTTONS_LEFT (8) and _RIGHT (12) (`IngameOptions.Draw`, IngameOptions.cs 1437-1457, 197, 370) | 1.0, 1.5, 2.0 | 66 of 66 lines (`write_options_dump`) | none | SPECIALFEATURE not written at mouse (0, 0) on either side |
| Hair window 2600-2605 (9c5b) | not run | 0 | 0 | not run (see below) |
| NPC chat 2500+ (9c6) | not run | 0 | 0 | not run |
| Reforge 304 (`DrawInventory`, Main.cs 42538) | not run | 0 | 0 | not run |
| Crafting slots 20000+ and new crafting toggles 20030/20031 (9c5, 9c5b) | not run | 0 | 0 | not run |
| Menu tail positions (`MenuItemPositions`, Main.cs 52244-52739) and point 2000 (`DrawMenu`, Main.cs 52938-52941) (9c6c) | not run | 0 | 0 | not run |

Vanilla values (the stored value at each scale; the unscaled position times the scale): toggle 11001 (1000, 300), 11003
(1000, 340); options 2900 at (792.5, 397.5) unscaled, 2930 at (1127.5, 396.67) unscaled, LEFT 8, RIGHT 12. The probe's
`pos=` lines are the stored values, and the Rust dumps use `stored(s)`; `diff` differs only in float text (Mono prints the float
with more digits), so the comparison is on the float32 values (`scratchpad/cmp3.py`: 0 mismatches for both files).

**What was done in the probe.** The toggles call the two public static draws directly. The options call `IngameOptions.Draw`
with the default state: `IngameOptions.Open()` before each scale (the draw carries bar and row animation state from one frame to
the next, and without the reset the 1.5 and 2.0 blocks were offset), the screen 1920 x 1080 and the mouse at (0, 0) set before
each scale (the first scale's draw left `Main.screenWidth` at 0). The probe loads the textures these draws read that
`DrawRecordProbe` does not load (`CraftToggle`, `ChestCraft`, `BlackTile`, `ColorBar`, `ColorBlip`, `ColorSlider`,
`Slider_Highlight`, `InventoryBack13`) and initialises the legacy text tables (`Lang.InitializeLegacyLocalization`, as the
DrawRecordProbe does at Program.cs 199 and 228; without it `Lang.menu` is empty and the options draw throws).

**Headless hover pass (a probe-side skip, not a producer difference).** `IngameOptions.Draw` ends with `Main.instance.DrawMouseOver()`
(cs 1462), the item and resource hover pass. It throws NullReferenceException in this headless run (its managers are not set up).
All producers and Shortcuts writes of the options draw are before it (cs 197-1457), so the probe catches the NRE only when the
stack has `DrawMouseOver`, prints `[lp] note ... DrawMouseOver skipped`, and keeps the recorded points. The hover pass records no
link points at mouse (0, 0) (its link-point writes, if any, are not in this dump; the only SetPosition calls in IngameOptions.cs are
1442 and 1453).

**Real texture sizes (the probe prints, all from `Images/` in this install).** Craft_Toggle_0 32x34, ChestCraft_0 32x34,
ColorBar 178x16, ColorSlider 11x25, Inventory_Back13 **52x52**. Rust side: the options draw pushes `OptionsDraw::InvBg` and the caller's
`draw_inv_bg` reads the real size from the assets (`item_tooltip.rs` 254), so the options draw is right for the real size; the
fixtures of `mouse_over.rs` (32x32), `dresser_window.rs` and `dresser_window_b.rs` (40x40) and `in_game_popups.rs` (30x30) differ, but
those producers are not in group 2 and were not changed. The options and toggle tests do not use these fixtures.

**Fixture gaps for the producers not run (not fixed here; the producer must be run before its fixture is changed).**
- Hair window (`hair_window.rs`, `hair_window_picker.rs`, `hair_window_grid.rs`, and the hair fixtures in `npc_chat_layers.rs`):
  `HAIR_BACK` is 300x100 in the tests, the earlier E3 read of the install gives `Images/HairStyleBack` 534x198. Its layout
  (`hair_layout`: `num2 = screen_w / 2 - back_w / 2`) depends on it, so the hand values in `layout_at_1024x768_and_1920x1080_with_a_300x100_back`
  and the picker and grid tests change with it. Also `HUE` 166x14 and `BAR` 166x14 (real Hue and ColorBar 178x16), `SLIDER` 8x12
  (real ColorSlider 11x25), `HIGHLIGHT` 170x18 and `BLIP` 1x1 (sizes of Slider_Highlight and ColorBlip not read here: ColorBlip
  is loaded by the probe, its size is not printed yet). This is the first thing to fix in the hair pass.
- NPC chat (`npc_chat_buttons.rs`, `npc_chat_layers.rs`): `QUICK_ICON` 20x20 and `CHAT_BACK` 500x120 are fixtures to check against the real
  files in the NPC chat pass.
- Crafting (`crafting.rs` 564-567, 711, 771): `Coin_0` is not in group 2's producer list here, so it is not changed. `Inventory_Back24` 52x52 needs the real size check in the crafting-slot pass.

**Not done (the producers left).** Hair window: the Rust side has no top-level draw; the three parts (`hair_window_buy.rs`,
`hair_window_picker.rs`, `hair_window_grid.rs`) are composed by a caller that does not exist yet, so the vanilla case needs the hair
state (`hairStart`, the unlocked hairstyle count, the player's hair and colour, `talkNPC` set, the picker bars). NPC chat: the vanilla
`NPCChatPanel.Draw` needs an open chat with choices, and the Rust fixture (`npc_chat_buttons.rs` `input()`) is one choice list
at the 1024 screen. Reforge 304 is inside `DrawInventory` (42538), which needs the full inventory state. Crafting slots 20000+ are in
`NewCraftingUI` (its own draw with the grid state). The menu tail and point 2000 are in `DrawMenu` (52244-52941), which needs the
menu state. Each needs its own vanilla case and its own Rust dump test, as the toggles and options had.

**Commands.** `tools/build-linkpoint-probe3.sh` (csc exit 0, 0 errors, 715 warnings, all pre-existing). Run (scratch
`scratchpad/e3run3`, exe renamed `LinkPointScaleProbe`): `SDL_VIDEODRIVER=offscreen SDL_AUDIODRIVER=dummy MONO_IOMAP=all timeout 180
./LinkPointScaleProbe` (rc 0, `[draw-probe] done`). Rust: `TRS_LINKPOINT3_DUMP=<file> cargo test --release --lib -p trs_ui --
--ignored write_toggle_dump` and `... write_options_dump`; `cargo test --release --lib -p trs_ui` (1262 passed, 0 failed, 4 ignored).
`cargo build --release --workspace` was not run in this pass (the change is trs_ui tests and the probe).

**Handoff.** Toggles and options are equal at three scales with their dumps. The next probe pass (E3d) takes the hair window
first: fix `HAIR_BACK` and the hair colour-bar fixtures to the real sizes (print them from the probe), write the vanilla case with
the hair state, and add the three-part Rust dump; then NPC chat, then reforge (DrawInventory), the crafting slots (NewCraftingUI),
and the menu tail (DrawMenu). The probe's headless hover-pass skip (above) applies to any producer that ends in a hover pass.

## Probe pass E2d status (2026-12-17)

Scope: the owed radials and hotbar dump of 9a8 (check (d) of probe pass E2). Code commit cea9fb9 (explicit paths; this status
is the second commit). Scratch only: the vanilla probe built from the host and csharp sources into `reports/probe-e2d/`
(gitignored) and run from a scratch folder (`scratchpad/e2d-run`, the runtime linked, `ProbeE2d` launcher and exe renamed,
its own empty `client-crashlog.txt`, so nothing was appended to the runtime). No real saves, sandbox or `input profiles.json`
(the probe uses the scratch `save/` folder). No snapshot, input bit, CALL op, command kind or dependency change.

**Files (new)**
- `csharp/spike/headless/ProbeE2d.cs`: entry `Terraria.PortDiag.ProbeE2dProgram`. Per tick: triggers from the script (Current;
  JustPressed and JustReleased from the previous tick), `PlayerInput.Triggers.Current.CopyInto(player)` (the real vanilla
  hold-time and cooldown counters), the transcribed key block, gate and `selectedItemState.Update()` (see the gap below), the
  real `ItemSlot.DrawRadialCircular` and `DrawRadialQuicks` called with a null batch (the opacity is read after the call).
- `csharp/spike/headless/probe_e2d_script.txt`: the 94-tick script, read by both sides (the tokens are documented in its header).
- `tools/build-probe-e2d.sh`: the build pattern of `build-probe-e2.sh` with the entry, the source and the output changed.
- `rust/crates/trs_input/src/probe_e2d.rs` (`#[cfg(test)]`, ignored test `write_probe_e2d_dump`, writes `e2d.rust.dump` into
  `$TRS_INPUT_DUMP_DIR`). Contains `SelState`, a test-side holder of `Player.SelectedItemState` (not a production port, 9a8 gap 1).
- `rust/crates/trs_input/src/controls.rs`: `hotbar_counters` is `pub(crate)` (visibility only). `lib.rs`: the `mod probe_e2d` line.

**Recipe**
- Build: `PROBE_E2D_OUT=<dir> tools/build-probe-e2d.sh` (csc exit 0, errors 0, warnings 716, all pre-existing).
- Run: `SDL_VIDEODRIVER=offscreen SDL_AUDIODRIVER=dummy MONO_IOMAP=all PROBE_E2D_SCRIPT=<script> timeout 100 ./ProbeE2d.bin.x86_64`
  (rc 0). The `tick=` lines are the dump; `e2d [...]` lines go to stderr.
- Rust: `TRS_INPUT_DUMP_DIR=<dir> cargo test --release --lib -p trs_input -- --ignored write_probe_e2d_dump` (1 passed).
- Compare: `grep '^tick=' run.out` against `e2d.rust.dump` with `diff` (the vanilla run prints other lines too; `input-check.py`
  is not used because the format is the radial-state line, not its field table).

**Results**

| Check | Compared | Matched | Fixed | Residual |
|---|---|---|---|---|
| (d) radials and hotbar: `sel`, `hot`, `buf`, `ovr`, `lnos`, `cd`, `hold`, `rs`, `dpad`, `circ`, `quick`, `cop`, `qa`, `qop`, `exc` | 94 ticks, 15 fields each | 94 of 94 lines equal (`diff` empty) | none needed | see the gaps |

Coverage of the 94 ticks: keys 1-10 with two keys pressed (the last wins), the item slot 10 and over path (`sel=12`, a filled
inventory slot and an air slot that `Select` rejects), plus and minus taps and a hold past the 16-tick hold time (`hold` to 11,
radial flag), the cooldown counting down from 8, the wheel (120, -120, 240, -360, with and without plus), dpad 1-4, circular
radial from the right and left sticks (the fallback to the last non-overridden selection), the circular opacity (17 ticks non-zero),
quick radial selection with `rs=0` (`qa=0` and `qa=2` are the choices the key block makes), the chat and inventory gates, the fancy
UI wheel gate, the hair-window-free scroll gate, and the required hold time of -1.

**Vanilla differences found:** none. No fix was needed; no production C# or Rust behaviour changed.

**Gaps and limits (why this is not the full check of 9a8)**
1. `Player.Update(0)` was NOT run. Its first `CaptureManager.Instance` read (Player.cs 24409 and 25371) runs the static
   constructor, which builds a `SpriteBatch` on a null `GraphicsDevice` (the first attempt, the `Player.UpdateCSharp` path via
   `PlayerBridge.RunVoidInt`, failed at `Utils.NextFloat` with a null `Main.rand`; with `Main.rand` set it failed at the
   `CaptureManager` constructor). So the probe transcribes Player.cs 25280-25411 line for line over the vanilla members
   (`DpadRadial`, `CircularRadial`, `QuicksRadial` `ChangeSelection`/`Update`, `selectedItemState.Select`/`Update`, and
   `HandleHotbarControls` by reflection). The transcription itself is not vanilla code: a line-level error in it would match
   the Rust side on both sides. The check of the key block's composition is therefore weaker than the check of the members it
   calls. The owed full check: `Player.Update(0)` with a device (or the 8a recorder), or a headless `CaptureManager` stand-in.
2. The quick actions (`QuickMount`, `QuickHeal`, `QuickBuff`, `QuickMana`) are not run, on either side: the probe prints the
   choice (`qa`). Their effects are the caller's (9a8 gap 6) and are not checked.
3. The hair window hover (Main.hairWindow) is not transcribed: the script has no hair token and the probe throws if the flag is
   set. `Main.DoScrollingInInventory()` is skipped on both sides (the inventory branch); the inventory's own scroll is not checked.
4. `SelectedItemState` on the Rust side is the test-side `SelState` (its rules are checked here against the vanilla struct, which
   is the one real output of this pass). The production port of `SelectedItemState` (9a8 gap 1) is still open.
5. The script's header comment numbers the blocks roughly; the tick numbers in the dump are the authority.
6. The `CopyInto` call runs the whole vanilla `CopyInto`; the Rust side runs only the hotbar counters (`controls::hotbar_counters`),
   which are the only part of `CopyInto` the hotbar reads.
7. Not run: `cargo build --release --workspace` (only `trs_input` changed, with a visibility change and a cfg(test) module).
   Unit tests: `timeout 100 cargo test --release --lib -p trs_input`: 749 passed, 0 failed, 9 ignored.

**Open points**
1. Decide whether the production `SelectedItemState` (9a8 gap 1) is ported from `SelState`'s rules (checked above) or kept in
   the 9f1 session. The rules match vanilla on this script.
2. Run the full `Player.Update(0)` for the key block once a device or a recorder stand-in exists (gap 1 above).

**Processes:** none left by this pass (checked with `pgrep` after the runs). No file in `runtime/` changed.

**Handoff:** check (d) is done for the hotbar and radial state against vanilla members (94 of 94 ticks equal). The key block's
composition and the quick action effects remain owed with the full `Player.Update` run.

## Probe pass E3e status (2026-12-17)

Scope: the owed producer dumps of group 2 after E3c (hair window 2600-2605, NPC chat 2500+, crafting slots 20000+ and 20030/20031,
reforge 304, menu tail and point 2000). This pass ran only step (1a), the real-size fixture fix for the hair window and the
inventory-back fixtures. Code commit 5c9118a (explicit paths: `csharp/spike/headless/LinkPointScaleProbe5.cs`,
`tools/build-linkpoint-probe5.sh`, and the trs_ui fixture files `hair_window.rs`, `hair_window_buy.rs`, `hair_window_grid.rs`,
`hair_window_picker.rs`, `dresser_window.rs`, `dresser_window_b.rs`, `mouse_over.rs`, `in_game_popups.rs`). This status is the
second commit. Scratch only: the probe built into `reports/linkpoint-probe5/` (gitignored) and ran from a copy of the Mono run
folder (`scratchpad/e3run5`), rc 0, no leftover process. No real saves, sandbox or `input profiles.json`.

**Real sizes (printed by probe5, all from `Images/` in this install).**

| Texture | Real size | Rust fixture before | Rust fixture now |
|---|---|---|---|
| `Images\HairStyleBack` (HAIR_BACK) | 534x198 | 300x100 | 534x198 |
| `Images\Hue` (HUE) | 178x16 | 166x14 | 178x16 |
| `Images\ColorBar` (BAR) | 178x16 | 166x14 | 178x16 |
| `Images\ColorSlider` (SLIDER) | 11x25 | 8x12 | 11x25 |
| `Images\ColorBlip` (BLIP) | 2x8 | 1x1 | 2x8 |
| `Images\UI\Slider_Highlight` (HIGHLIGHT) | 178x16 | 170x18 | 178x16 |
| `Images\Inventory_Back13` | 52x52 | 32x32 (mouse_over), 40x40 (dresser, dresser_b), 30x30 (popups) | 52x52 |
| `Images\Inventory_Back24`, `UI\CharCreation\CategoryPanelHighlight`, `Coin_0` | 52x52, 36x36, 12x112 | not used by a hair fixture | recorded only |

The controls_items.rs fixtures (BLIP 2x8, SLIDER 11x25, HIGHLIGHT 178x16) already matched the real sizes.

**Hand values re-derived from the C#.** Hair layout (Main.cs 44632-44637, `num2 = screenWidth / 2 - HairStyleBack.Width() / 2`):
1024x768 gives back [245, 444, 534, 198], picker [267, 486], grid [479, 462], arrow [461, 536]; 1920x1080 gives back [693, 600,
534, 198], picker [715, 642], grid [927, 618], arrow [909, 692] (test `layout_at_1024x768_and_1920x1080_with_a_534x198_back`).
Picker link points (Main.cs 44933-44985 `SetPosition(2600..2602, (num4, num3) + Size() / 2)`, with Hue 178x16 for 2600 and ColorBar
178x16 for 2601/2602, rows 486, 512, 538): 2600 (356, 494), 2601 (356, 520), 2602 (356, 546). Hue width is 178 in every bar
(Main.cs 44935-45417 divides by `Hue.Width()`), so the hue click at num4 + 89 is 0.5 and the luminosity right end is num4 + 178.
Dresser voice bar (Main.cs 45597-45610) divides by `Hue.Width()` too: its right-end test is at 303 + 178.

**Test changes (values follow from the sizes above, not from the Rust output).** `wheel_moves_five_per_notch_over_the_back_only`:
the outside-the-back point is bx + 600 (the back is 534 wide). `five_styles_have_no_arrows_and_start_at_zero`: the click on the arrow
spot is inside the 534-wide back, so the back claims the mouse; the test keeps the no-page and no-sound checks and drops the
`mouse_interface` assertion. Inventory_Back13 fixtures at 52x52: no test value changed (the producers read the size from the assets).

**Results.** `cargo test --release --lib -p trs_ui`: 1262 passed, 0 failed, 4 ignored (before the change: 1262 passed, the same count).
`cargo build --release --workspace` not run (test-only and fixture change in trs_ui). Probe5 build: csc exit 0, 0 errors.

**Not done (producers left; each needs its own vanilla case and Rust dump test).**
- Hair window 2600-2605 (three-part dump): the vanilla draw is `Main.DrawHairWindow()` (Main.cs 44625, protected instance method),
  gated on `talkNPC != -1`, no chat text, no inventory, no chest, no shop and not in the guide craft menu. Its points: 2603 and 2604
  (buy text, cs 44803 and 44860, MouseText measure), 2600-2602 (picker), 2605+m for m 0-14 (grid, cs 45025). The probe needs the
  hair textures (`Images/Player_Hair_*`, the 15 grid cells), `TextureAssets.Hue`, `ColorBar`, `ColorSlider`, `ColorBlip`,
  `ColorHighlight`, `HairStyleBack`, `InventoryBack`, `Hairstyles.UpdateUnlocks`, and a talked-to NPC index. Not written: the
  setup is larger than the time of this pass; the sizes above are its prerequisite.
- NPC chat 2500+ (`NPCChatPanel.Draw` with an open chat and choices), crafting slots 20000+ and toggles 20030/20031
  (`NewCraftingUI`, its grid state), reforge 304 (inside `DrawInventory`, Main.cs 42538; the DrawInventory state is the same blocker
  E3d reports), and the menu tail `MenuItemPositions` (Main.cs 52244-52739) with point 2000 (`DrawMenu`, 52938-52941): none was run.
- Crafting `Inventory_Back24` (52x52) and `Coin_0` (12x112) in crafting.rs were not compared; the NPC chat fixtures `QUICK_ICON`
  20x20 and `CHAT_BACK` 500x120 were not checked against the install (the probe prints only the names in the list above).

**Handoff.** The hair fixtures and the inventory-back fixtures now have the real sizes and the hand values match the C#. The next
step is the vanilla hair draw (probe `LinkPointScaleProbe5` can be extended with `Main.DrawHairWindow` and the hair state, which is
the only producer in this list that needs no inventory state), then NPC chat, then the NewCraftingUI and the DrawInventory/DrawMenu
producers (both blocked on the full inventory and menu state, as E3d reports).

## Answers on probe pass E2 and owed items (user, 2026-12-17)
- **Hotbar and radial check (9a8 part d): "Defer to step 10".** OWED in the parity checklist: it runs when `SelectedItemState` is ported with the player code in 10a/10b (a real `Player.Update` composition, not the E2d transcription). Step 9 closes without it.
- Also OWED (recorded): lock-on draw values (plate/cursor, need a device), the lock-on wall-collision case, `ControlsValues` dump, quick-action effects (9a8 gap 6), the vanilla comparisons for hair window 2600-2605, NPC chat 2500+, crafting slots 20000+/20030/20031, reforge 304, menu tail and point 2000 (E3e/E3d status lists), text dumps if E1 leaves any residual.
- Kind 23 open questions (to put to the user at the final report): clear also contexts 3/4/32 (chests, bank)? run in multiplayer instead of declining?

## Probe pass E1 status (2026-12-17)

Vanilla text dump: `csharp/spike/headless/TextProbe.cs` (build `tools/build-text-probe.sh`), run on a scratch copy; the English
texts come from `tools/text-dump-tables.py` (en-US JSON). Rust dumps: ignored tests `write_compose_text_dump`,
`write_slot_text_dump`, `write_page_text_dump` (trs_input; `text_dump.rs` is the test-only lookup). Comparer:
`tools/text-dump-check.py`. Commit 4301007 (harness, base inventory and super cart state in the dumps, 9c6 placeholders).

| Group | Compared | Matched | Fixed | Residual |
|---|---|---|---|---|
| Compose (gamepad hints, 9a6) | 13 of 15 | 13 | none needed | states 08 and 09 (navigator text; the Rust link text is a stub) not compared |
| Slot text (9c3b fixtures) | 30 | 27 | none in code; dump state fixed (base inventory, fixture 27 super cart) | fixtures 03, 19, 29 (below); caller-owned segments removed from the vanilla side: alternate-click Trash/Transfer/Sell (154), QuickMount build/attack (11) |
| Slot locks | 30 | 30 | none | none |
| Slot state (mouse/slot after presses) | 30 | 28 | none | fixtures 03 and 08: vanilla leaves the item where it was after the presses, the Rust view applies the swap or drop |
| Pages (9c4a2, 9c4b, 9c5, 9c6 rows) | 1702 lines | 1694 | none in code; 9c6 placeholders replaced with the vanilla English (LegacyMisc 82 "Back", UI.SwitchPage "Switch Page", LegacyMenu 235-238) | 8 lines: page 9 late text in base, banners_big, banners_small, craft_40_classic, craft_40_guide (vanilla context 35/22 branch, "Claim Banners" from UI.CyclePipsToBanners not produced); page 24 point 20030 empty in Rust (chest_new_crafting, new_crafting_no_chest, new_crafting_panel: vanilla "Select" and "Crafting Window") |

Open items from this pass:
- Fixture 03: the Rust view shows "SmartSelect: Drop Item" after the Grapple swap; vanilla does not. Fixtures 19 and 29: Rust shows "SmartSelect: Transfer" (take_personal set in the fixture); the probe's player has no space for the transfer.
- The 3 shop-row lines of page 13 (point 2700) throw in vanilla (Main.instance.shop is not set in the probe); they are not compared.
- The alternate-click table (GetAlternateClickAction) and the QuickMount build and fast-use entries are the caller's; the Rust fixtures do not model them, so the comparer removes them from the vanilla side and counts them. Modelling them is a gap, not a match.
- Verdict per row (decided from C#): the page 24 and page 9 late-text residuals are Rust gaps (vanilla text is the reference); no Rust code was changed for them in this pass.

## Probe pass E3d status (2026-12-17)

Scope: group 2 of the owed producer dumps at UI scales 1.0, 1.5 and 2.0 (vanilla draw against the Rust `stored(ui_scale)`):
builder toggles 6000+ (the two instance draws), info icons 1558+ (DrawInfoAccs), the inventory-level producers (stack 301, sort 302,
buffs 9000+, advisor 1570, inside Main.DrawInventory), side icons (the block replacer 6000 and torch swapper 6001, inside the builder
draw) and the slot points (ItemSlot.Draw: coins, ammo, armor, dye, misc dyes, chest, bank, shop, trash, reforge, guide). Code commit
bf7884e (explicit paths: `csharp/spike/headless/LinkPointScaleProbe4.cs`, `tools/build-linkpoint-probe4.sh`,
`rust/crates/trs_input/src/item_slot_gamepad.rs`, `rust/crates/trs_ui/src/link_points.rs`, `rust/crates/trs_ui/src/stack_to_chests.rs`,
`rust/crates/trs_ui/tests/inworld2.rs`); this status is the second commit. Scratch only: the probe built from the real `host/`,
`csharp/` and `tools/` sources into `reports/linkpoint-probe4/` (gitignored) and ran from a scratch copy of the Mono run folder
(`scratchpad/e3run4`, exe and launcher renamed to `LinkPointScaleProbe4`). No real saves, sandbox or `input profiles.json`. The run
exited rc 0 (`[draw-probe] done`); no processes left by this pass.

**What was done.** `LinkPointScaleProbe4.cs` (entry `LinkPointScaleProbe4Program.Main`, the E3b recorder: the points are set to a
NaN sentinel before each draw and read after it; `Points[id].Position = Position * UIScale`). The UI scale is set through the
private `_uiScaleUsed`, as in E3/E3b. The cases (all instance draws called on `Main.instance` by reflection, the Rust inputs of
inworld2.rs: screen 1152 x 864, mouse (300, 200), no hover, nothing carried, map style 1 unless the case says otherwise):
- `builder_all`: `DrawBuilderAccToggles(10, 77)` (Main.cs 48691) with `playerInventory`, every accessory and the torch swapper on,
  `builderAccStatus` = [0,1,0,1,1,2,3,0,1,1,1,0]; it calls `DrawBlockReplacementIcon` (43627) and `DrawTorchBiomeSwapIcon` (43667).
- `builder_ruler`: the same with only the ruler on (no torch swapper).
- `info_closed` / `info_open`: `DrawInfoAccs` (48048) with the watch 3 and compass 1, the inventory closed and open (horizontal icons).
- `inventory`: `Main.DrawInventory` (42072) with `playerInventory`, the default player (page 0, no buffs).
- `buffs`: the same on page 2 (`EquipPageSelected = 2`, `EquipPage = -1`, the tab code sets the page from it, Main.cs 43975), eight
  buffs in slots 0-7 (types 1-8).
- `advisor_narrow`: the same on an 800 x 600 screen (the advisor card is drawn in the grid only when `CanDrawAboveCoins` is false).
- `slot_*`: `ItemSlot.Draw(spriteBatch, inv, context, slot, (20, 20))` on empty items, at each context of DrawInventory and the
  shop/chest/bank/trash/reforge/guide draws; the dump prints every registered point the draw set (id and position).

**Results**

| Producer | Scales compared | Matched | Fixed | Residual |
|---|---|---|---|---|
| Builder toggles 6000-6011 incl. the side icons 6000/6001 (`builder_all`, `builder_ruler`) | 1.0, 1.5, 2.0 | 2 cases x 12 ids x 3 scales, and the counts (BUILDERACCCOUNT 12 and 2) | none (the Rust fixture is the real size for BlockReplace_0 72 x 22, Extra_211 104 x 24, BuilderIcons 160 x 32) | none |
| Info icons 1558-1569 (`info_closed`, `info_open`) | 1.0, 1.5, 2.0 | 2 cases x 12 ids x 3 scales, INFOACCCOUNT 2 | none (InfoIcon_13 18 x 18 as the fixture) | none |
| Stack to chests 301 (`inventory`, `buffs`, `advisor_narrow`) | 1.0, 1.5, 2.0 | 3 cases x 3 scales | **fixture**: `stack_to_chests.rs` tests used 40 x 40 for the chest stack textures; the real `ChestStack_0-3` is 32 x 30 (vanilla 42848-42849 reads it: 498 + 32 x 0.75 = 522, 244 + 30 x 0.75 = 266.5). The hit box is now 498..530 by 244..274 (`<= num81 + num83`, inclusive) | none (the dump used the real size) |
| Sort 302 (`inventory`, `buffs`, `advisor_narrow`) | 1.0, 1.5, 2.0 | 3 cases x 3 scales | none | none |
| Buffs 9000-9007 (`buffs`) | 1.0, 1.5, 2.0 | 8 x 3 values | none in the producer; see the note on `num20` below | none |
| Advisor card 1570 (`advisor_narrow`) | 1.0, 1.5, 2.0 | 3 of 3 | none | the card position input (num41 708, num42 463) is the vanilla intermediate of the 800-wide case (see the limits) |
| Slot points (`slot_*`, 27 draws incl. the hotbar -1) | 1.0, 1.5, 2.0 | ids: 27 of 27 (one representation: vanilla records nothing for the hotbar point -1, the Rust dump writes `id=-1`); positions 53.15 / 79.725 / 106.3 for every context | **fixture**: `link_points.rs` hand-value test used a 56 x 56 background; the real `Images/Inventory_Back*` is 52 x 52 (52 x 0.85 x 0.75 = 33.15, so the point is 20 + 33.15 = 53.15). The test now uses 52 and the vanilla values | none |

Vanilla (`scratchpad/e3run4/run.out`, the `[lp4] scale=... case=...` lines; extracted to `scratchpad/e3d-group2-vanilla.txt`, 336
lines) against the Rust dump (`TRS_LINKPOINT_DUMP4=scratchpad/e3d-group2-rust.txt`, the same 336 lines): `scratchpad/e3d-compare.py`
compares them as float32 values (Mono's `R` prints 9 digits): **0 differences** (216 unset, 120 set). The slot ids: the vanilla
lines (`scratchpad/e3d-slot-ids-vanilla.txt`) and the Rust ids (`scratchpad/e3d-slot-ids-rust.txt`, `write_group2_slot_point_ids`)
differ only in the hotbar line (vanilla records nothing, Rust `id=-1`).

Sample vanilla values at scale 1: 6000 (15.6, 37.3), 6001 (16.9, 62.6), 6002 (12.1, 79.1) in `builder_all`; 1558 (882.5, 365.5) and
1559 (882.5, 387.5) closed, 1558 (872.5, 365.5) and 1559 (892.5, 365.5) open; 301 (522, 266.5), 302 (556.5, 266.5); 9000 (1098, 451);
1570 (593, 488) at 800 wide; slot 0 (53.15, 53.15).

**Probe setup needed for DrawInventory (state the probe adds that the game has from its world and init; none of them changes a
link value, the dump checks the link points only).** The probe calls `Recipe.SetupRecipeGroups`, `Recipe.SetupRecipes`,
`ContentSamples.Initialize`, `MapHelper.Initialize` and the private `Initialize_Items` (Main.Initialize, Main.cs 6620, 6732, 6778-6783,
6878), creates the empty world arrays (projectiles, npcs, items; no chest objects), sets `maxTilesX/Y` to 0 for the inventory cases
(no world: the nearby-chest tile scan runs over no tiles; the Rust fixture has no chests), sets `CreativeMenu._initialized` (its
Initialize needs the creative power textures, which the probe's texture table does not load; with difficulty not 3 vanilla's
`CreativeUI.Draw` only sets `Enabled = false` after Initialize), and `AchievementAdvisor.LoadContent()` (the advisor's textures).
`Lang.InitializeLegacyLocalization` and `LanguageManager.SetLanguage(DefaultCulture)` as LinkPointScaleProbe3 does.

**Fixes (Rust, tests only; no producer code changed).** (1) `stack_to_chests.rs` fixture 40 x 40 -> 32 x 30 with the hit-test and
link expectations (522/266.5, 783/399.75, 1044/533). (2) `link_points.rs` slot hand value 56 -> 52 (53.15, 79.725, 106.3). Both
were fixture sizes, not a producer difference: the producers read the texture size, and the real sizes are the ones in the E3
list. The probe's own draws use the real sizes.

**Tests.** `cargo test --release --lib -p trs_ui -- stack_to_chests inventory_icons equip_page_buffs achievement_advisor inworld`:
94 passed, 1 ignored. `cargo test --release -p trs_ui --test inworld2`: 6 passed, 1 ignored (the dump). `cargo test --release --lib
-p trs_ui -- link_points`: 7 passed. `cargo test --release --lib -p trs_ui -- slot`: 54 passed. `cargo test --release --lib -p trs_input
-- item_slot`: 59 passed, 2 ignored (the dump, which passes with `TRS_LINKPOINT_SLOTS` set). The dumps: `TRS_LINKPOINT_DUMP4=<file>
cargo test --release -p trs_ui --test inworld2 -- --ignored write_group2_linkpoint_dump`; `TRS_LINKPOINT_SLOTS=<file> cargo test
--release -p trs_input --lib -- --ignored write_group2_slot_point_ids`. `cargo build --release --workspace` was not run in this pass
(the changes are tests and the probe; no non-test code changed).

**Commands** (scratch `scratchpad/e3run4`): `tools/build-linkpoint-probe4.sh` (csc exit 0, 0 errors, 715 warnings, all pre-existing);
run: `SDL_VIDEODRIVER=offscreen SDL_AUDIODRIVER=dummy MONO_IOMAP=all timeout 180 ./LinkPointScaleProbe4` (rc 0, `[draw-probe] done`).

**Not done (group 2 is closed for the producers in scope; these are not in this pass).**
- Hover and click paths of the builder toggles, the info icons and the slot points: the dumps are at the rest mouse (300, 200), which
  hovers nothing. The hover text and the click effects are the 8e1 checks, not link points.
- The page icons' EquipPage 1-3 sheets (E3b note) and the other page-2/3 buff variants: not dumped.
- Buffs at a map style 1 with the map drawn (`mH` 256, the minimap layer): the probe keeps `mH` at 0 (no map drawn), so `num20` is 174.
- The coin slots (context 1) and ammo slots (context 2) are checked with the player's inventory array and empty items only (no item in the slot, so no item-dependent draw).

**Limits.** (1) `num20` is `174 + mH` (Main.cs 42217); the probe has `mH = 0`. The Rust unit tests of `equip_page_buffs.rs` use
`TOP = 100` (the module's convention, `inventory_y` is `num20`), which is not vanilla's value for `mH = 0` (174): their expected
positions are for 100 and are NOT changed in this pass (a fixture choice, the producer is generic). The dump uses 174 and matches. A
caller that wires this block must pass `174 + mH`. (2) The advisor card's inputs (num41 708 = 800 - 92; num42 463 = 174 + 6 x 56 x
0.85 truncated, + 4 for the slots above 2) are the vanilla intermediates of the 800-wide case, taken from the vanilla values
(`(593, 488)` at scale 1), not recomputed from the Rust grid. (3) The probe bypasses `UIScaleMax` as E3/E3b did (the window size clamp is
the user's window check).

**Handoff:** the builder toggles, info icons, stack 301, sort 302, buffs 9000+, advisor 1570 and the slot points are equal to vanilla at
three UI scales (0 differences in 336 lines plus 27 slot ids). The two fixture sizes (stack chest 32 x 30, slot background 52 x 52)
are fixed. Open for the producer callers (not this pass): pass `num20 = 174 + mH` to the buff block and the real `num42` to the advisor
card. Remaining from plan 71's E3 list: the group 3 producers (E3c, LinkPointScaleProbe3) and the probe for the hover paths if wanted.


## Probe pass E1b status (2026-12-17)

Scope: close the E1 residuals (E1 status above) by deciding each one from the C#. Dumps: the same ignored tests (`write_compose_text_dump`,
`write_slot_text_dump`, `write_page_text_dump`, trs_input) with `TRS_TEXT_TABLES` = the E1 `english.tsv`, written to
`/tmp/claude-1000/s/098085521772/scratchpad/e1/rust2` (scratch). The vanilla dump is the E1 one (`vanilla-text.raw`, the probe
and TextProbe.cs unchanged in this pass, not re-run). Comparer: `tools/text-dump-check.py` (its output saved as
`/tmp/claude-1000/s/098085521772/scratchpad/e1/check2.out`). Code commit e05f7e9 (explicit paths, trs_input and the comparer).

| Group | Compared | Matched | E1 residual | E1b result |
|---|---|---|---|---|
| Compose (gamepad hints, states 1-15) | 15 | 15 | states 08 and 09 not compared | 08 and 09 now compared: the navigator text (page 0) equals vanilla |
| Slot text (fixtures 1-30) | 30 | 28 | 03, 19, 29 | 03 fixed; 19 and 29 OPEN (below) |
| Slot locks | 30 | 30 | none | none |
| Slot state | 30 | 30 | 03, 08 | 03 and 08 fixed |
| Pages (1702 lines) | 1702 | 1702 | page 9 late text (5 lines), page 24 point 20030 (3 lines) | all equal |

Vanilla lines that throw in the probe (not compared, 3 lines): state shop, shop_chest and shop_open, page 13 point 2700 (the shop row),
`NullReferenceException` in `UILinksInitializer+<>c.<Load>b__18_42` (`Main.instance.shop` is not set by the probe). Recorded as
vanilla-throws; the Rust side writes the same 3 lines without a compare.

### Decisions and fixes (from the C#)

1. Slot state 03 and 08 and slot text 03: `ItemSlot.cs` 4038-4043 (Grapple, `SwapEquip(inv, context, slot)`, ItemSlot.cs 3295-3420)
   moves the item into the equipment (`ArmorSwap`, `EquipSwap`), leaves the slot air and does not touch `Main.mouseItem`. So
   vanilla's "MouseLeft: Take / Grapple: Equip / SmartCursor: Favorite" with slot air and mouse air is the right state. The
   Rust views (the test `Fake` in item_slot_instructions.rs and `SlotView` in pages_inventory_text.rs) exchanged the item with the
   mouse: wrong, fixed (the view models no equipment: the slot takes air). Fixture 08: `DropSelectedItem` (Player.cs 5150-5160)
   removes the mouse item (vanilla mouse air after the drop); the Fake view now clears a non-air mouse. Tests updated:
   fixture_03 (text, slot, mouse, and the shift log lines of the default arm), fixture_08, the ref overload test, page point 0 with
   Grapple. The comparer was not changed for these; the dump is the same code path.
2. Page 9 late text (base, banners_big, banners_small, craft_40_classic, craft_40_guide, craft_40_pip point text):
   - the late text is `GetGamepadInstructions(Main.InPipBanner ? 35 : 22)` (UILinksInitializer.cs 1160). The slot helpers read the
     page facts at the call (banners, grid mode, guide menu), but the text host kept its own copies, never synced: fixed by
     `sync_text_facts` (pages_containers.rs), used by `context_text` and `craft_slot_text`.
   - base: `GetGamepadInstructions(int)` returns "" when `singleSlotArray[0]` is null (ItemSlot.cs 3983-3990). The probe's base row
     is the first single-item call, so vanilla's late text is empty; the Rust text host now models `single_set` (false until a
     single-item call). This is a probe-state fact; in the game the slot is set by the first frame.
   - craft_40_guide / craft_40_pip point 1501: `GetCraftSlotGamepadInstructions` returns "" in the guide menu (ItemSlot.cs 4615);
     fixed by the same sync.
3. Page 24 point 20030 (chest_new_crafting, new_crafting_no_chest, new_crafting_panel): vanilla's `OnSpecialInteracts` is
   `NewCraftingUI.GetGamepadInstructions` (NewCraftingUI.cs 267, 778-858). Ported in `new_crafting_page_text` (pages_crafting.rs):
   point 20000 gives 42, 20020 gives 7 (the guide item), 20001-20015 give 43, any other point gives the Select line plus 43. The
   hovered entry (`_hoveredEntry`) and `SelectedEntry` are not modelled (see gaps). Unit test in pages_containers.rs:
   `new_crafting_point_20030_text_is_the_window_text`.
4. Compose states 08 and 09: the UI branch is `UILinkPointNavigator.GetInstructions()` (PlayerInput.cs 1818-1820): the page 0 early
   text ("Close", "Switch menu"). The Rust dump calls `navigator_instructions_text` (pages_inventory.rs, test helper) with page 0.
   The comparer's skip rule for states 08 and 09 is removed.

### OPEN: slot fixtures 19 and 29 (not decided, STOP)

- Fixture 19 (ctx 8, empty slot, equippable broadsword in the mouse, `EmptyInventory()`): vanilla "MouseLeft: Place" only; Rust
  "MouseLeft: Place / SmartSelect: Transfer".
- Fixture 29 (ctx 5, prefix item in the mouse, `EmptyInventory()`): vanilla "MouseLeft: Place" only; Rust adds "SmartSelect: Transfer".
- The C# path: the context 8 group (ItemSlot.cs 4125-4237) closes at 4237 and falls through to the switch at 4238; `return s` at 4309
  belongs to the case 12/25/27/33 arm, not to group 8 (checked with the brace depth). Contexts 5 and 7 `break` (4385). Both
  reach the bottom part (4388-4404): `canQuickDropAt[context]` is false for 8 and 5 (ItemSlot.cs 409-416), so the Transfer line
  depends on `player.ItemSpace(Main.mouseItem).CanTakeItemToPersonalInventory` (Player.cs 39549-39570; with 58 empty slots it
  should be true). So the probe's output (no Transfer) contradicts the reading, and the cause is not visible in the source.
- I tried a `return s` at the end of group 8 and reverted it (it contradicts the brace structure above). Nothing of that is committed.
- Next step (needs the user's go, scratch only): a copy of TextProbe.cs that prints, for fixtures 19 and 29,
  `me().ItemSpace(Terraria.Main.mouseItem).CanTakeItemToPersonalInventory`, `canQuickDropAt[context]` (reflection) and the mouse
  item; build with `tools/build-text-probe.sh` into a scratch `OUT`, run the two rows only. Until then the Rust test
  `fixture_19_ctx8_empty_slot_equippable_mouse_transfer` encodes the C# reading and is marked OPEN in its doc comment; fixture 29
  stays as the view gives it.

### Caller-owned vanilla segments (removed from the vanilla side by the comparer, counted, not modelled)

The comparer removes a vanilla segment only when it matches `CALLER_TRASH` (`[g:4]`/`SmartSelect`: Trash, Transfer or Sell at the
end of the line; 154 segments) or `CALLER_QUICKMOUNT` (`QuickMount`: Attack, Build or Quick Use at the end; 11 segments). A Rust
segment is never removed. The producers and where the 10a caller supplies the inputs:

| Segment | C# producer (`pristine/Terraria/UI/ItemSlot.cs`) | Condition | Caller (10a) must supply |
|---|---|---|---|
| `[SmartSelect]: Trash` / `Transfer` / `Sell` (alternate click) | 4476-4495 (default arm of the mouse-air switch, `GetAlternateClickAction` at 4478, hint at 4481); the table 601-~680 | mouse air, contexts not 22/41/42/43/35 | `SlotHost::alternate_click_action` (Rust `item_slot_instructions.rs` 555; `SlotView.alternate`): the table GetAlternateClickAction 601-680 with `Options.DisableLeftShiftTrashCan`, `ControlInUse` and the shift actions. The fixtures keep it None. |
| `[QuickMount]: Quick Use` | 4516-4546 `TryEnteringFastUseMode`; `UI.QuickUseItem` 4524-4529 | the mouse's or slot's `CanBeQuickUsed` (4517-4523) | item facts `can_be_quick_used` on the mouse and the slot (`SlotItem`), from the item data (SetDefaults); the Rust entry is `item_slot_gamepad.rs` 339, called at `item_slot_instructions.rs` 570. |
| `[QuickMount]: Attack` / `Build` | 4547-4590 `TryEnteringBuildingMode`; `misc[60]` 4571, `misc[61]` 4575, `misc[63]` 4579; called from 4500-4502 | `IsABuildingItem` of the mouse or the slot (4549-4551) | item facts (damage, ammo, createTile, createWall) from the item data; the Rust entry is `item_slot_gamepad.rs` 382, called at `item_slot_instructions.rs` 571. |

The Rust entries exist; the fixtures leave the item facts unset, so they produce no such segment. The comparer's count is the gap
size, not a match: the 10a wiring must set those facts and the alternate-click table from the real items.

### Gaps and vanilla differences

- `_hoveredEntry` and `SelectedEntry` (NewCraftingUI.cs 242-248, 778-858) are not modelled in the Rust page 24 text; the probe rows
  do not set them. The hover branch (quick craft line) is open for the 10a/gamepad hover probe.
- Fixtures 19 and 29: open as above.
- The singleSlotArray null state is a probe fact; the game sets it on the first frame.
- No vanilla difference was added. The SlotView and Fake swap now follow vanilla (the equipment is not modelled).

### Counts and checks

- `cargo build --release --workspace` (rust/): finished.
- `timeout 600 cargo test --release --lib -p trs_input`: 751 passed, 0 failed, 11 ignored (the ignored tests are the dump writers and
  the earlier probes; run only with their env vars).
- Ignored dump tests run (named probe, scratch dir, `TRS_TEXT_TABLES` set): `write_compose_text_dump`, `write_slot_text_dump`,
  `write_page_text_dump`: all three wrote their dumps.
- Comparer: `differences: 2` (fixtures 19 and 29, both OPEN). Exit status 1 for those two only.
- Not run: the vanilla TextProbe (unchanged in this pass), any hash check, any live client or play check, the other write_* dump
  tests (an earlier broad `--ignored write_` run failed for missing env vars, nothing was written there).
- No processes started by this pass (cargo only, bounded). Nothing in `~/.local/share/Terraria`, `~/.cache/ref-sandbox-1` or the
  user's input profiles was read or written.

### Handoff

- Ask the user for the go on the TextProbe copy (fixture 19 and 29 trace above). Without it, E1 stays open for 19 and 29 only.
- The 10a wiring must fill the alternate-click table and the quick-mount item facts (the table above).
- Hover and selected entries of page 24 (NewCraftingUI 242-248 and the hover branch) are the next gap for the gamepad probe.

## Probe pass E1c status (2026-12-18)

Scope: the OPEN item of E1b (slot fixtures 19 and 29, "SmartSelect: Transfer"). Code commit 92d1905 (explicit paths:
`rust/crates/trs_input/src/item_slot_instructions.rs`, `tools/text-dump-check.py`); this status is the second commit.

**Finding: the premise of E1b was wrong, and the cause is the comparer, not the C#, the probe state or the Rust code.**
Vanilla does print "SmartSelect: Transfer" for both fixtures. The E1 raw dump (`scratchpad/e1/vanilla-text.raw`, lines 72 and
102) already has `MouseLeft: Place   SmartSelect: Transfer   QuickMount: Attack`. The comparer's `CALLER_TRASH` rule
(alternate-click Trash/Transfer/Sell) matched "SmartSelect: Transfer" as a segment anywhere in the line and removed it from the
vanilla side. That text is not the alternate-click table: it is the producer's own bottom part (ItemSlot.cs 4401-4404), reached
when the mouse is NOT air. The alternate-click table (cs 4476-4495) is only in the mouse-air arm. The E1b table of caller-owned
segments was therefore wrong for the bottom part. Removing "QuickMount: Attack" first then left "Transfer" at the end of the
line in E1b's reading, which is why the stripped line looked like "MouseLeft: Place" only.

**Measured values (scratch probe, `scratchpad/e1c/src/TextProbe.cs` = a copy of the committed TextProbe with a print-only
addition; built with the E1 refs to `scratchpad/e1c/build/TextProbe.exe`, run in the copy `scratchpad/e1c/run` with the same
Mono launcher; the committed TextProbe.cs is unchanged; outputs `scratchpad/e1c/run2.out`, its `[dbg]` and `[fact]` lines):**

| Field | fixture 19 (ctx 8) | fixture 29 (ctx 5) |
|---|---|---|
| `canQuickDropAt[context]` (ItemSlot.cs 409-416, reflection) | false | false |
| mouse item | Copper Broadsword (type 3508), stack 1, not air | same |
| `player.ItemSpace(mouse)`: CanTakeItem / VoidVault | true / false | true / false |
| `CanTakeItemToPersonalInventory` (Player.cs 39549-39570, 246-252) | true | true |
| empty inventory slots | 58 | 58 |
| `Lang.misc[76]` (Transfer) / `inter[121]` (Drop Item) / `misc[54]` (Take) | Transfer / Drop Item / Take | same |
| vanilla text (raw, before the comparer) | `MouseLeft: Place   SmartSelect: Transfer   QuickMount: Attack` | same |

So the C# path is: not quick-drop, CanTakeItemToPersonalInventory true, so Transfer (4401-4404); then the building entry adds
QuickMount: Attack (4547-4551 with IsABuildingItem: useStyle 1, useTime 20 > 0, damage 9, ammo 0 -> LegacyMisc 60).

**Decision by side:** the comparer was wrong (it stripped a non-caller segment). The Rust views (fixtures 19 and 29 with
`take_personal`) were right on Transfer. The E1b question is closed.

**What else was wrong (the real residual):** the QuickMount segments (11 slot lines) were removed from vanilla as "caller-owned".
They are item-fact rules (cs 4547-4590) whose Rust entry exists (`try_entering_building_mode`); the fixtures did not set the
facts. Fixed in the Rust fixtures, not in the code: the item facts of the vanilla items, from the `[fact]` lines of the scratch
probe (damage, ammo, useStyle, useTime, createTile, createWall, CanBeQuickUsed):
- Copper Shortsword (3507): damage 5, useStyle 13, useTime 13, no ammo -> Attack. Copper Broadsword (3508): damage 9, useStyle 1,
  useTime 20 -> Attack. Torch (8): damage -1, useStyle 1, useTime 10, createTile 4 -> Build. Gel (23): not a building item.
- `item_slot_instructions.rs`: helpers `shortsword`, `broadsword`, `torch`; applied in `dump_fixture` to fixtures 2, 4, 5, 6, 7,
  9, 11, 13, 17, 19, 29 (the dump is the one the comparer reads); the unit tests of 19 and 29 set the same facts and expect
  "QuickMount: Attack" in vanilla's order (Place, Transfer, Attack); test lookup gets `LegacyMisc.60` = "Attack".
- The other unit tests (e.g. fixtures 02-17 in the test module) do not set the facts; they test other lines and still pass. The
  dump and the unit tests of those fixtures differ on the building facts: a known inconsistency to align later.

**Comparer change (`tools/text-dump-check.py`):** (1) alternate-click Trash/Transfer/Sell removal only for slot fixtures whose
vanilla mouse is air (`[ins-slot-state] ... mouse=air:`), and always kept for page lines (page lines carry no mouse state; the
E1 page rows were compared with that rule). (2) The QuickMount removal is gone (the facts are modelled now).

**Results (scratch dumps `scratchpad/e1c/rust/` from the three ignored dump tests with `TRS_TEXT_TABLES=scratchpad/e1/english.tsv`;
comparer output `scratchpad/e1c/check4.out`, exit 0):**

| Group | Compared | Equal |
|---|---|---|
| Compose (states 1-15) | 15 | 15 |
| Slot text | 30 | 30 |
| Slot locks | 30 | 30 |
| Slot state | 30 | 30 |
| Pages | 1702 | 1702 |

"differences: 0". Caveat that remains, counted and not modelled: the comparer still removes 4 vanilla segments from slot lines,
"SmartSelect: Trash" in mouse-air fixtures 02, 04, 07 and 10 (the alternate-click table, cs 601-680 with Options, ShiftInUse,
chest and reforge state; the Rust fake `alt` is unset). Modelling it needs the table port (the 10a caller), not a fixture value,
so it is not set by hand here. Slot 30/30 is therefore "equal after removing the 4 caller-owned alternate-click segments".
Page rows: 152 alternate segments removed in total (slot 4 + page rows), as before.

**Tests and build.** `cargo test --release --lib -p trs_input -- item_slot`: 59 passed, 2 ignored. `cargo test --release --lib -p
trs_input`: 751 passed, 0 failed, 11 ignored. `cargo build --release --workspace`: finished. The three dump tests ran (scratch).
The compose and page dumps run via `instructions::tests::write_compose_text_dump` and `pages_inventory::tests::write_page_text_dump`.

**Not run:** no hash, no game, no play test, no live client. The probe run was bounded (`timeout 300`), it exited 0; no processes
left (checked with pgrep). Nothing was read from or written to `~/.local/share/Terraria`, `~/.cache/ref-sandbox-1`, or the user's
input profiles.

**Open:** (1) the 4 alternate-click segments (fixtures 02, 04, 07, 10): the table port is the 10a caller's job, as E1b said. (2)
align the building facts of the unit tests of fixtures 02-17 with the dump (cosmetic for the dump, but two sources now). (3) the
page 24 hover and selected entries (E1b gap) are unchanged.

**Handoff:** E1 slot text is 30/30 with the 4 caller-owned alternate-click segments removed; fixtures 19 and 29 are closed (the
Transfer line was never a difference). The next text work is the alternate-click table (10a) and the page 24 hover entries.

## Kind 23 extension status (2026-12-18)

Scope (user decision 2026-12-18): the hover clear of `newAndShiny` also covers the open chest and the banks, as vanilla's
`ItemSlot.LeftClick` (ItemSlot.cs 893) and `RightClick` (1621) clear it for every array. Compile and unit tests only: no probe,
no battery, no live driver, no game run, no hash check. No snapshot change, no input bit, no new CALL op or command kind, no item
rows for entry 917, no new dependency.

**Final layout (kind 23, CALL 866 op 23)**

| item | value |
|---|---|
| command kind / entry / unit | 23 `CLEAR_NEW_AND_SHINY` / 917 / 57 (unchanged); `PLAYER_UNIT_COUNT` 58, `PLAYER_ENTRY_SLOTS` 928 (unchanged) |
| record `ints` | `[0]` context, `[1]` slot, `[2]` facts word: bit 0 `pending`, bits 1..=30 reserved (negative or reserved bit = malformed) |
| contexts and slot ranges | 0 and 2: owner's inventory `Player.inventory`, slots 0..=57. 3: open chest `Main.chest[player.chest]` (`player.chest >= 0`), slots 0..=39. 4: open bank piggy (`player.chest` -2 `bank`), safe (-3 `bank2`), forge (-4 `bank3`), slots 0..=39. 32: void vault (-5 `bank4`), slots 0..=39 |
| CALL 866 op 23 | `SLOT_FX_CLEAR_NEW_AND_SHINY` 23; i2 context, i3 slot (unchanged; the executor resolves the array) |
| Rust verdict order | `Malformed` (word; context not in {0, 2, 3, 4, 32}; slot outside the context's range), `Multiplayer` (netMode != 0), `NotLocal`, `Pending`, `Clear` |
| C# executor order | local player and netMode 0; the context's array (context 0/2: slot 0..57; 3: `Main.chest[p.chest]` exists; 4: `p.chest` -2, -3 or -4; 32: `p.chest` -5); slot in range (`< length`, and 0..39 for the chest-like contexts); no pending action; then `newAndShiny = false` |
| router | `RouteInput.container` (`Player.chest`); contexts 3, 4, 32 push the clear only (slot 0..39), never the click records; `ClickRouter.clear_sent` is `(context, container, slot)` |

**Files (code commit, explicit paths)**
- `rust/crates/terraria_rs/src/player/clear_new_cmd.rs`: `CHEST_LAST_SLOT` 39, `last_slot(context)`, the chest and bank verdicts, the
  doc comments; tests `a_record_clears_chest_and_bank_slots`, the malformed-context list (1, 5, 8, 29, 33, -1), the multiplayer and
  entry tests for context 3 and a bank slot.
- `rust/crates/terraria_rs/src/player.rs`: the kind 23 and op 23 doc comments only.
- `rust/crates/trs_client/src/click_router.rs`: `RouteInput.container`, `hover_clear` (shared by the owner's inventory and the chest
  contexts), the chest branch of `route_slot`; tests `a_chest_or_bank_hover_sends_its_clear_and_nothing_else`,
  `a_chest_hover_without_the_flag_sends_nothing_and_pending_blocks_it`, `the_same_slot_of_another_container_sends_its_own_clear`, and
  the updated `pending_actions_send_no_clear_and_other_contexts_send_none`.
- `rust/crates/trs_client/src/senders.rs`: the sender doc; `kind_23_record_is_context_slot_and_the_facts_word` extended to contexts
  3, 4 and 32 (round trip).
- `csharp/common/PortDiag/PlayerSlotCalls.cs`: the op 23 executor per context, the kind 23 comment, and the VANILLA DIFFERENCE comment
  on the multiplayer decline (decision 113, until step 13). Hand-written; no rewriter.

**Tests (all run, all pass)**
- `cargo build --release --workspace`: finished, 0 errors.
- `timeout 200 cargo test --release --lib -p terraria_rs`: 1967 passed, 0 failed.
- `timeout 200 cargo test --release --lib -p trs_client`: 168 passed, 0 failed.
- `timeout 200 cargo test --release --lib -p trs_ui`: 1262 passed, 0 failed, 4 ignored. The last status recorded 1 ignored; trs_ui
  was not edited here, so the change of the ignored count is not from this extension (not investigated).
- `tools/build-server.sh`: `csc exit=0 errors=0 warnings=710`. `tools/build-host.sh`: `csc exit=0 errors=0 warnings=715`
  (warning counts unchanged).

**What was NOT run:** no probes, no batteries, no live driver, no game, no hash checks (compile and unit tests only).

**Gaps and differences**
1. **Multiplayer declines** (kinds 16-23 in netMode != 0). VANILLA DIFFERENCE until step 13 (decision 113). Recorded in the C#
   comment and here; in multiplayer the sparkle stays on chest, bank and inventory slots.
2. **Other arrays are not cleared**: armour, dyes, the NPC shop rows and the other contexts (1, 5 to 29, 33 ...) still keep the
   sparkle. Not in the user's extension; still a difference to decide. The shop's buy-once clear is kind 10 (`ShopClearNew`).
3. **Router has no caller yet** (as before). The chest caller must read the flag from the open container rows of the snapshot
   (`ContainerSection.rows`, `CONTAINER_ROWS` 40) and pass `container = player.chest` (the snapshot's container key). The flag in the
   chest rows is the item record's `new_and_shiny`; not verified in a live run.
4. **Slot range 0..39.** A world chest resized above 40 comes only from a multiplayer message (`MessageBuffer` 155), which declines;
   the executor checks the array length too. A single-player chest is 40 slots (`Chest.DefaultMaxItems`).
5. **Only the clear.** Chest and bank clicks (take, transfer, quick stack) are not routed; their branches are the chest sub-step's.
6. **Hover key includes the container**, so the same slot of piggy and safe sends its own clear. A container switch while the
   pointer stays on the same slot in the same snapshot is the only case that waits for the next hover (not seen in code reading).

**Layout row for VALIDATION_RULES:** kind 23 `CLEAR_NEW_AND_SHINY`, entry 917, CALL 866 op 23; record `[context, slot, facts word]`;
contexts 0/2 (slot 0..57), 3, 4, 32 (slot 0..39); verdicts Malformed, Multiplayer, NotLocal, Pending, Clear.

**Handoff.** The chest caller (the open-container hover in `trs_client`) feeds `RouteInput` from the snapshot container rows and
`container` from `Player.chest`; then the live check of the sparkle on a chest slot waits for the user's play test (`tools/PLAYTEST_9.md`).
