// plan 71, T2 (sub-step 9a0b): the FNA behaviour probe. NOT RUN and NOT COMPILED in 9a0b (only written; the user's go runs
// tools/build-fna-probe.sh and the run recipe below).
//
// What it measures on the installed FNA.dll (FNA's SDL3 backend by default, see rust/crates/trs_input/src/fna_facts.md):
//   1. SDL key to Keys: synthetic KEY_DOWN / KEY_UP events for each row of KeyRows, in the layout mode of the run
//      (FNA_PROBE_LAYOUT=keycode, the default, or scancode, which sets FNA_KEYBOARD_USE_SCANCODES=1 before FNA loads).
//   2. Dead zones: a virtual gamepad (SDL_AttachVirtualJoystick) with scripted axes; GamePad.GetState in the three modes.
//   3. Wheel: SDL_EVENT_MOUSE_WHEEL steps; Mouse.GetState().ScrollWheelValue after each step.
//   4. Key repeat (text output and key state) and text input (one BMP char, one surrogate pair).
//   5. Focus loss with a key held (is the key still pressed?).
//
// Each row prints the SOURCE column (the value the source read predicts, computed here from the same formulas and
// constants as the FNA source at commit ee5f78d) and the MEASURED column (what FNA produced), and a verdict.
// Output format (one row per line, tab separated; first line is the column header, then a run header):
//   # fna_probe run layout=<keycode|scancode> sdl=<SDL_GetVersion> backend=<SDL3|SDL2 from FNA_PLATFORM_BACKEND> keycode_options=<default|value>
//   FNA_PROBE <section> <label> source=<value> measured=<value> verdict=<agrees|differs|no-measure|error>
// verdict=agrees when the strings are equal (floats: |a-b| <= 0.0005); no-measure when FNA could not be asked (the
// gamepad did not attach, the Game did not tick); error when an exception was caught for that row (its text follows).
//
// Environment (all optional):
//   FNA_PROBE_LAYOUT=keycode|scancode   default keycode.
//   FNA_PROBE_KEYCODE_OPTIONS=<value>   sets SDL_KEYCODE_OPTIONS before FNA starts; default: not set (SDL default).
//   SDL_VIDEO_DRIVER=dummy              set by the run recipe so no real window is needed (set by the script if absent).
// Run it in a scratch folder with copies of runtime/FNA.dll and runtime/FNA.dll.config. It reads and writes no save,
// no profile and no game file.
//
// Requires: libSDL3.so.0 (dynamic loader name below), the game's FNA.dll on the reference list, and a host that loads
// FNA.dll.config (the same host as runtime/Terraria uses; mono is not on PATH on this machine).
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Input;

namespace Terraria.PortDiag;

public static class FnaProbeProgram
{
	// SDL3 native library name on Linux (installed as /usr/lib/libSDL3.so.0). FNA's own dllmap uses the same file.
	private const string Sdl = "libSDL3.so.0";

	// SDL3 constants from /usr/include/SDL3 (checked by reading the headers, plan 71 9a0b).
	private const uint SDL_INIT_JOYSTICK = 0x00000200u;
	private const uint SDL_INIT_GAMEPAD = 0x00002000u;
	private const uint EV_KEY_DOWN = 0x300u;
	private const uint EV_KEY_UP = 0x301u;
	private const uint EV_TEXT_INPUT = 0x303u;
	private const uint EV_MOUSE_WHEEL = 0x403u;
	private const uint EV_WINDOW_FOCUS_LOST = 0x20fu;
	private const uint EV_WINDOW_FOCUS_GAINED = 0x210u;
	private const int SDL_JOYSTICK_TYPE_GAMEPAD = 1;
	private const int SDL_GAMEPAD_AXIS_LEFTX = 0;
	private const int SDL_GAMEPAD_AXIS_LEFTY = 1;
	private const int SDL_GAMEPAD_AXIS_RIGHTX = 2;
	private const int SDL_GAMEPAD_AXIS_RIGHTY = 3;
	private const int SDL_GAMEPAD_AXIS_LEFT_TRIGGER = 4;
	private const int SDL_GAMEPAD_AXIS_RIGHT_TRIGGER = 5;
	private const int SDL_GAMEPAD_BUTTON_SOUTH = 0;

	// FNA constants (GamePad.cs, commit ee5f78d). Computed in single precision as the source does.
	private const float LeftDeadZone = 7849.0f / 32768.0f;
	private const float RightDeadZone = 8689.0f / 32768.0f;
	private const float TriggerThreshold = 30.0f / 255.0f;
	private const float AxisDivisor = 32767.0f;

	[StructLayout(LayoutKind.Sequential)]
	private struct VirtualJoystickDesc
	{
		public uint version;      // SDL_INIT_INTERFACE: sizeof the struct (136 on a 64-bit host)
		public ushort type;
		public ushort padding;
		public ushort vendor_id;
		public ushort product_id;
		public ushort naxes;
		public ushort nbuttons;
		public ushort nballs;
		public ushort nhats;
		public ushort ntouchpads;
		public ushort nsensors;
		public ushort padding2a;
		public ushort padding2b;
		public uint button_mask;
		public uint axis_mask;
		public IntPtr name;
		public IntPtr touchpads;
		public IntPtr sensors;
		public IntPtr userdata;
		public IntPtr Update;
		public IntPtr SetPlayerIndex;
		public IntPtr Rumble;
		public IntPtr RumbleTriggers;
		public IntPtr SetLED;
		public IntPtr SendEffect;
		public IntPtr SetSensorsEnabled;
		public IntPtr Cleanup;
	}

	[DllImport(Sdl)] [return: MarshalAs(UnmanagedType.I1)]
	private static extern bool SDL_InitSubSystem(uint flags);

	[DllImport(Sdl)] [return: MarshalAs(UnmanagedType.I1)]
	private static extern bool SDL_SetHint([MarshalAs(UnmanagedType.LPUTF8Str)] string name,
		[MarshalAs(UnmanagedType.LPUTF8Str)] string value);

	[DllImport(Sdl)]
	private static extern int SDL_GetVersion();

	[DllImport(Sdl)] [return: MarshalAs(UnmanagedType.I1)]
	private static extern bool SDL_PushEvent(IntPtr ev);

	[DllImport(Sdl)]
	private static extern uint SDL_AttachVirtualJoystick(ref VirtualJoystickDesc desc);

	[DllImport(Sdl)]
	private static extern IntPtr SDL_OpenJoystick(uint instanceId);

	[DllImport(Sdl)] [return: MarshalAs(UnmanagedType.I1)]
	private static extern bool SDL_SetJoystickVirtualAxis(IntPtr joystick, int axis, short value);

	[DllImport(Sdl)] [return: MarshalAs(UnmanagedType.I1)]
	private static extern bool SDL_SetJoystickVirtualButton(IntPtr joystick, int button, [MarshalAs(UnmanagedType.I1)] bool down);

	[DllImport(Sdl)]
	private static extern void SDL_UpdateJoysticks();

	// The SDL3 event union is 128 bytes; the fields are written at the offsets from SDL_events.h.
	private const int EventSize = 128;

	private static readonly StringBuilder Output = new StringBuilder();

	public static int Main(string[] args)
	{
		string layout = Environment.GetEnvironmentVariable("FNA_PROBE_LAYOUT") ?? "keycode";
		if (layout == "scancode")
		{
			// FNA reads this once, when its platform class loads; set it before the Game is created.
			Environment.SetEnvironmentVariable("FNA_KEYBOARD_USE_SCANCODES", "1");
		}
		string optionsEnv = Environment.GetEnvironmentVariable("FNA_PROBE_KEYCODE_OPTIONS");
		if (Environment.GetEnvironmentVariable("SDL_VIDEO_DRIVER") == null)
		{
			Environment.SetEnvironmentVariable("SDL_VIDEO_DRIVER", "dummy");
		}

		try
		{
			SDL_InitSubSystem(SDL_INIT_JOYSTICK | SDL_INIT_GAMEPAD);
			if (optionsEnv != null)
			{
				SDL_SetHint("SDL_KEYCODE_OPTIONS", optionsEnv);
			}
			int v = SDL_GetVersion();
			string backend = Environment.GetEnvironmentVariable("FNA_PLATFORM_BACKEND") == "SDL2" ? "SDL2" : "SDL3";
			Header("#", "fna_probe run layout=" + layout + " sdl=" + v + " backend=" + backend
				+ " keycode_options=" + (optionsEnv ?? "default"));
			Header("#", "columns: FNA_PROBE section label source measured verdict");

			using (var game = new ProbeGame())
			{
				game.IsFixedTimeStep = false;
				TextInputEXT.TextInput += ch => textChars.Add(ch);
				game.RunOneFrame();

				RunKeyRows(game, layout);
				RunWheel(game);
				RunRepeatAndText(game);
				RunFocus(game);
				RunGamepad(game);
				RunSecondPad(game);
			}
		}
		catch (Exception e)
		{
			// Documents what the probe needs when the headless run cannot create a window or tick the game.
			Header("error", "probe-setup needs=SDL_VIDEO_DRIVER=dummy, libSDL3.so.0, runtime FNA.dll.config host: "
				+ e.GetType().Name + ": " + e.Message);
			Flush();
			return 2;
		}
		Flush();
		return 0;
	}

	private sealed class ProbeGame : Game
	{
		protected override void Draw(GameTime gameTime)
		{
			// No graphics device in the probe: nothing to draw.
		}
	}

	private static readonly List<char> textChars = new List<char>();

	// ---- 1. SDL key to Keys -------------------------------------------------------------------------------------
	// label, SDL3 keycode, SDL3 scancode, source Keys in keycode mode, source Keys in scancode mode.
	// Values from SDL_keycode.h and SDL_scancode.h (SDL3); names from FNA's INTERNAL_keyMap / INTERNAL_scanMap.
	private static readonly KeyRow[] KeyRows =
	{
		new KeyRow("a", 0x61u, 4, "A", "A"),
		new KeyRow("azerty_key_with_a_symbol", 0x61u, 20, "A", "Q"),       // the Q position: scancode decides in scancode mode
		new KeyRow("z", 0x7Au, 29, "Z", "Z"),
		new KeyRow("digit_1", 0x31u, 30, "D1", "D1"),
		new KeyRow("space", 0x20u, 44, "Space", "Space"),
		new KeyRow("return", 0x0Du, 40, "Enter", "Enter"),
		new KeyRow("kp_enter", 0x40000058u, 88, "Enter", "Enter"),
		new KeyRow("backspace", 0x08u, 42, "Back", "Back"),
		new KeyRow("escape", 0x1Bu, 41, "Escape", "Escape"),
		new KeyRow("tab", 0x09u, 43, "Tab", "Tab"),
		new KeyRow("minus", 0x2Du, 45, "OemMinus", "OemMinus"),
		new KeyRow("less_iso_key", 0x3Cu, 100, "OemBackslash", "OemBackslash"),
		new KeyRow("left", 0x40000050u, 80, "Left", "Left"),
		new KeyRow("up", 0x40000052u, 82, "Up", "Up"),
		new KeyRow("f1", 0x4000003Au, 58, "F1", "F1"),
		new KeyRow("kp_1", 0x40000059u, 89, "NumPad1", "NumPad1"),
		new KeyRow("left_shift", 0x400000E1u, 225, "LeftShift", "LeftShift"),
		new KeyRow("unmapped_e_acute", 0xE9u, 0, "none", "none"),
	};

	private sealed class KeyRow
	{
		public readonly string Label;
		public readonly uint Keycode;
		public readonly int Scancode;
		public readonly string SourceKeycodeMode;
		public readonly string SourceScancodeMode;

		public KeyRow(string label, uint keycode, int scancode, string srcKeycodeMode, string srcScancodeMode)
		{
			Label = label;
			Keycode = keycode;
			Scancode = scancode;
			SourceKeycodeMode = srcKeycodeMode;
			SourceScancodeMode = srcScancodeMode;
		}
	}

	private static void RunKeyRows(ProbeGame game, string layout)
	{
		foreach (KeyRow row in KeyRows)
		{
			string source = layout == "scancode" ? row.SourceScancodeMode : row.SourceKeycodeMode;
			try
			{
				PushKey(EV_KEY_DOWN, row.Scancode, row.Keycode, false);
				game.Tick();
				string measured = PressedNames();
				PushKey(EV_KEY_UP, row.Scancode, row.Keycode, false);
				game.Tick();
				Emit("key", row.Label, source, measured, Verdict(source, measured));
			}
			catch (Exception e)
			{
				Emit("key", row.Label, source, "-", "error " + e.GetType().Name + ": " + e.Message);
			}
		}
	}

	// ---- 2. Dead zones (virtual gamepad) -------------------------------------------------------------------------
	private static void RunGamepad(ProbeGame game)
	{
		IntPtr joy = IntPtr.Zero;
		try
		{
			var desc = new VirtualJoystickDesc();
			desc.version = (uint)Marshal.SizeOf(typeof(VirtualJoystickDesc));
			desc.type = SDL_JOYSTICK_TYPE_GAMEPAD;
			desc.naxes = 6;
			desc.nbuttons = 15;
			desc.axis_mask = 0x3Fu;
			desc.button_mask = 0x7FFFu;
			desc.name = Marshal.StringToHGlobalAnsi("fna-probe-virtual-pad");
			uint id = SDL_AttachVirtualJoystick(ref desc);
			if (id == 0)
			{
				Emit("gamepad", "attach", "virtual-pad", "not-attached", "no-measure");
				return;
			}
			joy = SDL_OpenJoystick(id);
			for (int i = 0; i < 3; i++)
			{
				SDL_UpdateJoysticks();
				game.Tick();
			}
			bool connected = GamePad.GetState(PlayerIndex.One).IsConnected;
			Emit("gamepad", "attach", "connected", connected ? "connected" : "not-connected",
				connected ? "agrees" : "no-measure");

			// Sticks: raw Sint16 values; FNA divides by 32767 (Y inverted). Source column from the FNA formulas.
			short[] raws = { 0, 4000, 9830, 16384, 32767 };
			foreach (short raw in raws)
			{
				SetAxis(joy, SDL_GAMEPAD_AXIS_LEFTX, raw);
				SetAxis(joy, SDL_GAMEPAD_AXIS_LEFTY, 0);
				game.Tick();
				float x = raw / AxisDivisor;
				EmitFloat("deadzone.independent", "left_x raw=" + raw, ExcludeAxis(x, LeftDeadZone),
					GamePad.GetState(PlayerIndex.One, GamePadDeadZone.IndependentAxes).ThumbSticks.Left.X);
				EmitFloat("deadzone.circular", "left_x raw=" + raw, ExcludeCircularX(x, LeftDeadZone),
					GamePad.GetState(PlayerIndex.One, GamePadDeadZone.Circular).ThumbSticks.Left.X);
				EmitFloat("deadzone.none", "left_x raw=" + raw, x,
					GamePad.GetState(PlayerIndex.One, GamePadDeadZone.None).ThumbSticks.Left.X);
			}

			// Stick direction bit: the bit is set on the PROCESSED value tested against the dead zone (quirk, plan 71 9b3).
			foreach (short raw in new short[] { 9830, 13000, 14000 })
			{
				SetAxis(joy, SDL_GAMEPAD_AXIS_LEFTX, raw);
				game.Tick();
				bool sourceBit = ExcludeAxis(raw / AxisDivisor, LeftDeadZone) > LeftDeadZone;
				bool measuredBit = HasFlag(GamePad.GetState(PlayerIndex.One), "LeftThumbstickRight");
				EmitBool("stick_bit", "left_right raw=" + raw, sourceBit, measuredBit);
				SetAxis(joy, SDL_GAMEPAD_AXIS_LEFTX, 0);
				game.Tick();
			}

			// Triggers: raw 0..32767 scale; the button bit uses the processed trigger against TriggerThreshold.
			short[] trig = { 3000, 6000, 16384 };
			foreach (short t in trig)
			{
				SetAxis(joy, SDL_GAMEPAD_AXIS_LEFT_TRIGGER, t);
				game.Tick();
				// SDL maps a joystick trigger axis v to (v + 32768) / 2 before FNA reads it (measured: raw 0 reads as 0.5).
				int sdlTrigger = (t + 32768) / 2;
				float tv = sdlTrigger / AxisDivisor;
				float processed = Clamp01(ExcludeAxis(tv, TriggerThreshold));
				EmitFloat("trigger.independent", "left raw=" + t + " sdl=" + sdlTrigger, processed,
					GamePad.GetState(PlayerIndex.One, GamePadDeadZone.IndependentAxes).Triggers.Left);
				EmitBool("trigger.button_bit", "left raw=" + t + " sdl=" + sdlTrigger, processed > TriggerThreshold,
					HasFlag(GamePad.GetState(PlayerIndex.One), "LeftTrigger"));
			}
			SetAxis(joy, SDL_GAMEPAD_AXIS_LEFT_TRIGGER, 0);

			// Button: SDL South is XNA A.
			SDL_SetJoystickVirtualButton(joy, SDL_GAMEPAD_BUTTON_SOUTH, true);
			game.Tick();
			EmitBool("button", "south=A", true, GamePad.GetState(PlayerIndex.One).Buttons.A == ButtonState.Pressed);
			SDL_SetJoystickVirtualButton(joy, SDL_GAMEPAD_BUTTON_SOUTH, false);
			game.Tick();
		}
		catch (Exception e)
		{
			// The pad (if attached) is left to the process exit; the probe runs once per layout.
			Emit("gamepad", "error", "-", "-", "error " + e.GetType().Name + ": " + e.Message);
		}
	}

	// ---- 2b. Slot assignment: a second virtual pad takes the second slot (FNA: the first free slot, connect order) ----
	private static void RunSecondPad(ProbeGame game)
	{
		try
		{
			var desc = new VirtualJoystickDesc();
			desc.version = (uint)Marshal.SizeOf(typeof(VirtualJoystickDesc));
			desc.type = SDL_JOYSTICK_TYPE_GAMEPAD;
			desc.naxes = 6;
			desc.nbuttons = 15;
			desc.axis_mask = 0x3Fu;
			desc.button_mask = 0x7FFFu;
			desc.name = Marshal.StringToHGlobalAnsi("fna-probe-virtual-pad-2");
			uint id = SDL_AttachVirtualJoystick(ref desc);
			if (id == 0)
			{
				Emit("slot", "second pad", "connected", "not-attached", "no-measure");
				return;
			}
			SDL_OpenJoystick(id);
			for (int i = 0; i < 3; i++)
			{
				SDL_UpdateJoysticks();
				game.Tick();
			}
			bool two = GamePad.GetState(PlayerIndex.Two).IsConnected;
			Emit("slot", "second pad takes slot two", "connected", two ? "connected" : "not-connected");
		}
		catch (Exception e)
		{
			Emit("slot", "second pad", "connected", "-", "error " + e.GetType().Name + ": " + e.Message);
		}
	}

	// ---- 3. Wheel --------------------------------------------------------------------------------------------------
	private static void RunWheel(ProbeGame game)
	{
		// Steps as SDL3 reports them (float y). Source (float model, the source read): each event adds y * 120 to a float
		// and ScrollWheelValue is the int cast of the sum, so the delta of one step is (int)(y * 120) for these steps.
		float[] steps = { 1.0f, 0.5f, 0.5f, -1.0f, 2.5f, -0.5f };
		foreach (float y in steps)
		{
			int before = Mouse.GetState().ScrollWheelValue;
			PushWheel(y);
			game.Tick();
			int after = Mouse.GetState().ScrollWheelValue;
			EmitInt("wheel", "y=" + y.ToString(CultureInfo.InvariantCulture) + " delta", (int)(y * 120f), after - before);
		}
	}

	// ---- 4. Repeat and text --------------------------------------------------------------------------------------
	private static void RunRepeatAndText(ProbeGame game)
	{
		textChars.Clear();
		PushKey(EV_KEY_DOWN, 42, 0x08u, false); // Backspace, first press
		game.Tick();
		string firstState = PressedNames();
		string firstText = CharList();
		textChars.Clear();

		PushKey(EV_KEY_DOWN, 42, 0x08u, true); // Backspace repeat
		game.Tick();
		string repeatState = PressedNames();
		string repeatText = CharList();
		textChars.Clear();

		PushKey(EV_KEY_UP, 42, 0x08u, false);
		game.Tick();

		// Source: a press adds Back and emits char 8 (U+0008); a repeat changes no key state and emits it again.
		Emit("repeat", "backspace press", "pressed=Back text=U+0008", "pressed=" + firstState + " text=" + firstText,
			Verdict("pressed=Back text=U+0008", "pressed=" + firstState + " text=" + firstText));
		Emit("repeat", "backspace repeat", "pressed=Back text=U+0008", "pressed=" + repeatState + " text=" + repeatText,
			Verdict("pressed=Back text=U+0008", "pressed=" + repeatState + " text=" + repeatText));

		// Text: U+00E9 (one char), then a surrogate pair U+1F600 (two chars, D83D DE00).
		textChars.Clear();
		PushText("é");
		game.Tick();
		Emit("text", "e_acute utf8", "text=U+00E9", "text=" + CharList(), Verdict("text=U+00E9", "text=" + CharList()));
		textChars.Clear();
		PushText("\U0001F600");
		game.Tick();
		Emit("text", "emoji utf8", "text=U+D83D,U+DE00", "text=" + CharList(),
			Verdict("text=U+D83D,U+DE00", "text=" + CharList()));
	}

	// ---- 5. Focus ------------------------------------------------------------------------------------------------
	private static void RunFocus(ProbeGame game)
	{
		PushKey(EV_KEY_DOWN, 4, 0x61u, false);
		game.Tick();
		PushEventType(EV_WINDOW_FOCUS_LOST);
		game.Tick();
		string after = PressedNames();
		// Source: focus loss only sets IsActive false; the key stays pressed until its key-up arrives.
		Emit("focus", "key held across focus loss", "pressed=A", "pressed=" + after, Verdict("pressed=A", "pressed=" + after));
		PushKey(EV_KEY_UP, 4, 0x61u, false);
		game.Tick();

		// Regain: a focus-gained event with no key event in between keeps the key held (source: FOCUS_GAINED sets IsActive).
		PushKey(EV_KEY_DOWN, 4, 0x61u, false);
		game.Tick();
		PushEventType(EV_WINDOW_FOCUS_LOST);
		game.Tick();
		PushEventType(EV_WINDOW_FOCUS_GAINED);
		game.Tick();
		string regained = PressedNames();
		Emit("focus", "key held across loss and regain", "pressed=A", "pressed=" + regained,
			Verdict("pressed=A", "pressed=" + regained));
		PushKey(EV_KEY_UP, 4, 0x61u, false);
		game.Tick();
	}

	// ---- helpers -------------------------------------------------------------------------------------------------

	private static string PressedNames()
	{
		var names = new List<string>();
		KeyboardState ks = Keyboard.GetState();
		foreach (Keys k in Enum.GetValues(typeof(Keys)))
		{
			if (k != Keys.None && ks.IsKeyDown(k))
			{
				names.Add(k.ToString());
			}
		}
		return names.Count == 0 ? "none" : string.Join(",", names);
	}

	private static string CharList()
	{
		if (textChars.Count == 0)
		{
			return "none";
		}
		var parts = new List<string>();
		foreach (char c in textChars)
		{
			parts.Add("U+" + ((int)c).ToString("X4"));
		}
		return string.Join(",", parts);
	}

	// The direction and trigger bits are not public properties of GamePadState; they are the internal field `buttons`
	// of GamePadButtons, set in the GamePadState constructor (GamePadState.cs). The probe reads that field by reflection.
	private static bool HasFlag(GamePadState state, string flagName)
	{
		FieldInfo field = typeof(GamePadButtons).GetField("buttons", BindingFlags.NonPublic | BindingFlags.Instance);
		if (field == null)
		{
			throw new InvalidOperationException("GamePadButtons.buttons not found: FNA source differs from ee5f78d");
		}
		var bits = (Buttons)field.GetValue(state.Buttons);
		var flag = (Buttons)Enum.Parse(typeof(Buttons), flagName);
		return (bits & flag) == flag;
	}

	private static float Clamp01(float v) => v < 0f ? 0f : (v > 1f ? 1f : v);

	// FNA GamePad.ExcludeAxisDeadZone: shift the value toward zero by the dead zone, then divide by the remaining range.
	private static float ExcludeAxis(float value, float deadZone)
	{
		if (value < -deadZone)
		{
			value += deadZone;
		}
		else if (value > deadZone)
		{
			value -= deadZone;
		}
		else
		{
			return 0.0f;
		}
		return value / (1.0f - deadZone);
	}

	// Circular mode applied to a single axis value with y = 0 (the probe only moves X).
	private static float ExcludeCircularX(float x, float deadZone)
	{
		float length = Math.Abs(x);
		if (length <= deadZone)
		{
			return 0f;
		}
		float newLength = (length - deadZone) / (1.0f - deadZone);
		float scaled = x * (newLength / length);
		return scaled;
	}

	private static void SetAxis(IntPtr joy, int axis, short value)
	{
		SDL_SetJoystickVirtualAxis(joy, axis, value);
		SDL_UpdateJoysticks();
	}

	private static void PushKey(uint type, int scancode, uint keycode, bool repeat)
	{
		IntPtr ev = Marshal.AllocHGlobal(EventSize);
		try
		{
			ZeroEvent(ev);
			Marshal.WriteInt32(ev, 0, (int)type);
			Marshal.WriteInt32(ev, 16, 0);                    // windowID
			Marshal.WriteInt32(ev, 20, 1);                    // which (keyboard id)
			Marshal.WriteInt32(ev, 24, scancode);             // scancode
			Marshal.WriteInt32(ev, 28, (int)keycode);         // key (keycode)
			Marshal.WriteByte(ev, 36, (byte)(type == EV_KEY_DOWN ? 1 : 0)); // down
			Marshal.WriteByte(ev, 37, (byte)(repeat ? 1 : 0));              // repeat
			SDL_PushEvent(ev);
		}
		finally
		{
			Marshal.FreeHGlobal(ev);
		}
	}

	private static void PushWheel(float y)
	{
		IntPtr ev = Marshal.AllocHGlobal(EventSize);
		try
		{
			ZeroEvent(ev);
			Marshal.WriteInt32(ev, 0, (int)EV_MOUSE_WHEEL);
			Marshal.WriteInt32(ev, 20, 1);                    // which
			Marshal.WriteInt32(ev, 24, BitConverter.ToInt32(BitConverter.GetBytes(0f), 0)); // x
			Marshal.WriteInt32(ev, 28, BitConverter.ToInt32(BitConverter.GetBytes(y), 0));  // y
			SDL_PushEvent(ev);
		}
		finally
		{
			Marshal.FreeHGlobal(ev);
		}
	}

	private static void PushText(string text)
	{
		byte[] utf8 = Encoding.UTF8.GetBytes(text + "\0");
		IntPtr str = Marshal.AllocHGlobal(utf8.Length);
		IntPtr ev = Marshal.AllocHGlobal(EventSize);
		try
		{
			Marshal.Copy(utf8, 0, str, utf8.Length);
			ZeroEvent(ev);
			Marshal.WriteInt32(ev, 0, (int)EV_TEXT_INPUT);
			Marshal.WriteIntPtr(ev, 24, str);                // text pointer
			SDL_PushEvent(ev);
		}
		finally
		{
			Marshal.FreeHGlobal(ev);
			// str stays allocated until the process exits: SDL reads it when the event is polled.
		}
	}

	private static void PushEventType(uint type)
	{
		IntPtr ev = Marshal.AllocHGlobal(EventSize);
		try
		{
			ZeroEvent(ev);
			Marshal.WriteInt32(ev, 0, (int)type);
			SDL_PushEvent(ev);
		}
		finally
		{
			Marshal.FreeHGlobal(ev);
		}
	}

	private static void ZeroEvent(IntPtr ev)
	{
		for (int i = 0; i < EventSize; i += 8)
		{
			Marshal.WriteInt64(ev, i, 0L);
		}
	}

	private static string Verdict(string source, string measured)
	{
		return source == measured ? "agrees" : "differs";
	}

	private static void Emit(string section, string label, string source, string measured, string verdict)
	{
		// Emitted as: section label source measured verdict. The verdict is passed in or derived above.
		Output.Append("FNA_PROBE\t").Append(section).Append('\t').Append(label).Append("\tsource=").Append(source)
			.Append("\tmeasured=").Append(measured).Append("\tverdict=").Append(verdict).Append('\n');
	}

	private static void Emit(string section, string label, string source, string measured)
	{
		Emit(section, label, source, measured, Verdict(source, measured));
	}

	// Header-style line (the run header, the column header, the setup error).
	private static void Header(string tag, string text)
	{
		Output.Append(tag).Append(' ').Append(text).Append('\n');
	}

	private static void EmitFloat(string section, string label, float source, float measured)
	{
		string s = source.ToString("F4", CultureInfo.InvariantCulture);
		string m = measured.ToString("F4", CultureInfo.InvariantCulture);
		string verdict = Math.Abs(source - measured) <= 0.0005f ? "agrees" : "differs";
		Emit(section, label, s, m, verdict);
	}

	private static void EmitInt(string section, string label, int source, int measured)
	{
		Emit(section, label, source.ToString(CultureInfo.InvariantCulture),
			measured.ToString(CultureInfo.InvariantCulture));
	}

	private static void EmitBool(string section, string label, bool source, bool measured)
	{
		Emit(section, label, source ? "set" : "clear", measured ? "set" : "clear");
	}

	private static void Flush()
	{
		Console.Write(Output.ToString());
		Output.Clear();
	}
}
