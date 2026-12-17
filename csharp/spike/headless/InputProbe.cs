// plan 71, T1 (sub-step 9a0a): the vanilla raw-input probe. It reads a scripted input file (input_script.tsv, format in
// rust/crates/trs_input/src/replay.rs), routes vanilla's XNA reads to it through Terraria.PortDiag.InputRaw (the rewriter
// mode `input-raw`, applied only on the user's go), runs vanilla's own PlayerInput.UpdateInput once per tick, and prints
// one dump line per tick. The Rust harness (trs_input::replay) prints the raw part of the same line from the same script;
// tools/input-check.py compares the two.
//
// Environment:
//   INPUT_SCRIPT=<input_script.tsv>   required.
//   INPUT_LOCKS=<name,...>            the initial locked buttons (script 5: A). Optional.
//   INPUT_UI_LINK=1                    the UI run (UILinkPointNavigator.Available true). Optional.
// Run it in a scratch folder: the save path is <current directory>/save, so PlayerInput.Initialize reads no real profile.
// The user's input profiles.json is never read here (a copy in a temp dir only, decision D13).
//
// Output, one line per tick, prefix "[input] ", tokens in this order:
//   raw part (also in the Rust dump):
//     tick=<n> focus=<0|1> keys=<names|-> mouse=<x>,<y> wheel=<n> buttons=<5 chars> pad=<0|1> padbuttons=<names|-> sticks=<lx>,<ly>,<rx>,<ry> triggers=<lt>,<rt>
//     Values are what PlayerInput received (InputRaw.Last*). Names are sorted by ordinal byte order; floats print as F3.
//   vanilla part (the Rust port prints these from 9a4 on; the comparer skips a field the other side does not print):
//     mode=<InputMode int> cursor=<CursorMode int> writing=<0|1> pmouse=<x>,<y> pscroll=<n> psticks=<lx>,<ly>,<rx>,<ry>
//     cur=<bits> old=<bits> jp=<bits> jr=<bits>
//   cur/old/jp/jr are the Triggers.Current/Old/JustPressed/JustReleased sets, one character per name in
//   PlayerInput.KnownTriggers order ('1' or '0').
//
// Probe only: the game object is constructed so that vanilla's statics exist; it is not run (no window). Not built by any
// script in 9a0a: tools/build-input-probe.sh exists and is not run until the user says so.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Text;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Input;
using Terraria.GameInput;

namespace Terraria.PortDiag;

public static class InputProbeProgram
{
	private sealed class ScriptTick
	{
		public int Tick;
		public bool Focus;
		public List<Keys> Keys = new List<Keys>();
		public int MouseX;
		public int MouseY;
		public int Wheel;
		public bool[] Buttons = new bool[5];
		public bool Pad;
		public List<Buttons> PadButtons = new List<Buttons>();
		public float[] Sticks = new float[4];
		public float[] Triggers = new float[2];
	}

	[STAThread]
	private static void Main()
	{
		string save = Path.Combine(Environment.CurrentDirectory, "save");
		Directory.CreateDirectory(save);
		Program.SavePath = save;
		// The embedded libraries load from the exe's manifest resources, as in UiLayoutProbeProgram.
		AppDomain.CurrentDomain.AssemblyResolve += (object sender, ResolveEventArgs sargs) =>
		{
			string resourceName = new AssemblyName(sargs.Name).Name + ".dll";
			string text = Array.Find(typeof(Program).Assembly.GetManifestResourceNames(), (string element) => element.EndsWith(resourceName));
			if (text == null) return null;
			using Stream stream = Assembly.GetExecutingAssembly().GetManifestResourceStream(text);
			byte[] array = new byte[stream.Length];
			stream.Read(array, 0, array.Length);
			return Assembly.Load(array);
		};
		string path = Environment.GetEnvironmentVariable("INPUT_SCRIPT");
		if (string.IsNullOrEmpty(path))
		{
			Console.Error.WriteLine("INPUT_SCRIPT is not set");
			Environment.ExitCode = 2;
			return;
		}
		List<ScriptTick> script = ReadScript(path);
		Run(script);
	}

	[MethodImpl(MethodImplOptions.NoInlining)]
	private static void Run(List<ScriptTick> script)
	{
		// Constructing the game creates vanilla's Main instance and the statics PlayerInput reads; it is not run.
		using (var game = new DrawProbeGame())
		{
			PlayerInput.Initialize();
			// The fixed state of the Rust replay (trs_input::replay::replay_env): the local player's centre at 400,300 with a
			// fresh Player (the held item is air), the locked buttons of the run (INPUT_LOCKS, comma-separated; script 5 locks A),
			// and for the UI run (INPUT_UI_LINK=1) the state that makes UILinkPointNavigator.Available true: the inventory is open
			// (UILinkPointNavigator.cs 115-125 returns true while Main.playerInventory is set).
			// Main.gameMenu starts true (Main.cs 1945): the keyboard then reads the KeyboardUI bindings (PlayerInput.cs 1497; Space is
			// MouseLeft there). The replay is in the world, so the menu is off.
			global::Terraria.Main.gameMenu = false;
			global::Terraria.Main.myPlayer = 0;
			global::Terraria.Main.player[0] = new Player();
			global::Terraria.Main.LocalPlayer.Center = new Vector2(400f, 300f);
			// Main.Initialize creates the chroma painter (Main.cs 10810; its ctor starts the RGB SDK, which this run does not load).
			// PressKey is empty (ChromaHotkeyPainter.cs 248-250), so an instance without fields is the vanilla no-op here.
			global::Terraria.Main.ChromaPainter = (global::Terraria.GameContent.ChromaHotkeyPainter)RuntimeHelpers.GetUninitializedObject(typeof(global::Terraria.GameContent.ChromaHotkeyPainter));
			// Main.GameViewMatrix is built in DrawProbeGame.Initialize, which this run does not call; the pad path reads its zoom
			// (PlayerInput.cs 1242). An 800x600 viewport override with no device gives the identity zoom (replay_env's default view).
			global::Terraria.Main.GameViewMatrix = new global::Terraria.Graphics.SpriteViewMatrix(null);
			global::Terraria.Main.GameViewMatrix.SetViewportOverride(new global::Microsoft.Xna.Framework.Graphics.Viewport(0, 0, 800, 600));
			SetLockedButtons(Environment.GetEnvironmentVariable("INPUT_LOCKS"));
			if (Environment.GetEnvironmentVariable("INPUT_UI_LINK") == "1") global::Terraria.Main.playerInventory = true;
			// Player.ResetControls (Player.cs 30272), private: called through reflection as Update_ReadInput does. Looked up here,
			// after the assembly resolver is set (Player's metadata loads ReLogic).
			MethodInfo resetControlsMethod = typeof(Player).GetMethod("ResetControls", BindingFlags.NonPublic | BindingFlags.Instance);
			foreach (ScriptTick t in script)
			{
				Apply(t);
				FocusHelper.IsSelectedApplication = t.Focus;
				// The raw part shows only the keyboard read of this tick; a tick without focus does not read it (Main.cs 18584).
				InputRaw.LastKeyboard = default(KeyboardState);
				// Vanilla's order (Main.DoUpdate_HandleInput, Main.cs 18572-18584): UpdateInput runs first and uses the keyboard
				// state read on the previous tick (Main.keyState); then oldKeyState = keyState and keyState is read. So the keys
				// of tick N are processed at tick N+1. The read goes through the same routed source (the rewriter does not route
				// Main.cs 18584, plan 71, 9a0a gap).
				PlayerInput.UpdateInput();
				global::Terraria.Main.oldKeyState = global::Terraria.Main.keyState;
				global::Terraria.Main.keyState = FocusHelper.AllowInputProcessing ? InputRaw.KeyboardGetState() : default(KeyboardState);
				// Player.Update_ReadInput (Player.cs 28825-28828): ResetControls, then CopyInto for the local player (no chat, sign,
				// chest or block input: the defaults here). Then the words of Capture, with the Script source: the light readings are
				// Local-only and are not in the words yet (plan 71, 9f1 gap 3); the request bits and the idle bit are the same for every source.
				Player lp = global::Terraria.Main.LocalPlayer;
				resetControlsMethod.Invoke(lp, null);
				PlayerInput.Triggers.Current.CopyInto(lp);
				_words = SimInput.Capture(lp, SimInput.Script);
				Console.WriteLine("[input] " + Dump(t));
			}
		}
	}

	private static SimHost.NativePlayerInput _words;

	private static void SetLockedButtons(string names)
	{
		var locked = new List<string>();
		if (!string.IsNullOrEmpty(names)) locked.AddRange(names.Split(','));
		typeof(PlayerInput).GetField("_buttonsLocked", BindingFlags.NonPublic | BindingFlags.Static).SetValue(null, locked);
	}

	private static void Apply(ScriptTick t)
	{
		InputRaw.KeyboardSource = () => new KeyboardState(t.Keys.ToArray());
		InputRaw.MouseSource = () => new MouseState(
			t.MouseX, t.MouseY, t.Wheel,
			t.Buttons[0] ? ButtonState.Pressed : ButtonState.Released,
			t.Buttons[2] ? ButtonState.Pressed : ButtonState.Released,
			t.Buttons[1] ? ButtonState.Pressed : ButtonState.Released,
			t.Buttons[3] ? ButtonState.Pressed : ButtonState.Released,
			t.Buttons[4] ? ButtonState.Pressed : ButtonState.Released);
		InputRaw.GamePadSource = (PlayerIndex index) =>
		{
			if (!t.Pad || index != PlayerIndex.One) return default(GamePadState);
			Buttons flags = (Buttons)0;
			foreach (Buttons b in t.PadButtons) flags |= b;
			return new GamePadState(
				new GamePadThumbSticks(new Vector2(t.Sticks[0], t.Sticks[1]), new Vector2(t.Sticks[2], t.Sticks[3])),
				new GamePadTriggers(t.Triggers[0], t.Triggers[1]),
				new GamePadButtons(flags),
				new GamePadDPad());
		};
	}

	private static string Dump(ScriptTick t)
	{
		var sb = new StringBuilder();
		sb.Append("tick=").Append(t.Tick);
		sb.Append(" focus=").Append(t.Focus ? "1" : "0");
		KeyboardState kb = InputRaw.LastKeyboard;
		var keyNames = kb.GetPressedKeys().Select(k => k.ToString()).ToList();
		keyNames.Sort(string.CompareOrdinal);
		sb.Append(" keys=").Append(NamesField(keyNames));
		MouseState ms = InputRaw.LastMouse;
		sb.Append(" mouse=").Append(ms.X).Append(',').Append(ms.Y);
		sb.Append(" wheel=").Append(ms.ScrollWheelValue);
		sb.Append(" buttons=");
		sb.Append(ms.LeftButton == ButtonState.Pressed ? '1' : '0');
		sb.Append(ms.RightButton == ButtonState.Pressed ? '1' : '0');
		sb.Append(ms.MiddleButton == ButtonState.Pressed ? '1' : '0');
		sb.Append(ms.XButton1 == ButtonState.Pressed ? '1' : '0');
		sb.Append(ms.XButton2 == ButtonState.Pressed ? '1' : '0');
		GamePadState pad = InputRaw.LastGamePadOne;
		sb.Append(" pad=").Append(pad.IsConnected ? "1" : "0");
		var padNames = new List<string>();
		foreach (Buttons b in (Buttons[])Enum.GetValues(typeof(Buttons)))
		{
			long v = (long)b;
			if (v == 0 || (v & (v - 1)) != 0) continue; // single bits only
			if (pad.IsButtonDown(b)) padNames.Add(b.ToString());
		}
		padNames.Sort(string.CompareOrdinal);
		sb.Append(" padbuttons=").Append(NamesField(padNames));
		Vector2 l = pad.ThumbSticks.Left, r = pad.ThumbSticks.Right;
		sb.Append(" sticks=").Append(F3(l.X)).Append(',').Append(F3(l.Y)).Append(',').Append(F3(r.X)).Append(',').Append(F3(r.Y));
		sb.Append(" triggers=").Append(F3(pad.Triggers.Left)).Append(',').Append(F3(pad.Triggers.Right));

		// Vanilla part.
		sb.Append(" mode=").Append((int)PlayerInput.CurrentInputMode);
		sb.Append(" cursor=").Append((int)PlayerInput.SettingsForUI.CurrentCursorMode);
		sb.Append(" writing=").Append(PlayerInput.WritingText ? "1" : "0");
		sb.Append(" pmouse=").Append(PlayerInput.MouseX).Append(',').Append(PlayerInput.MouseY);
		sb.Append(" pscroll=").Append(PlayerInput.ScrollWheelDelta);
		sb.Append(" psticks=").Append(F3(PlayerInput.GamepadThumbstickLeft.X)).Append(',').Append(F3(PlayerInput.GamepadThumbstickLeft.Y))
			.Append(',').Append(F3(PlayerInput.GamepadThumbstickRight.X)).Append(',').Append(F3(PlayerInput.GamepadThumbstickRight.Y));
		sb.Append(" words=0x").Append(_words.Controls.ToString("x8", CultureInfo.InvariantCulture)).Append(",0x").Append(_words.Requests.ToString("x8", CultureInfo.InvariantCulture));
		sb.Append(" cur=").Append(TriggerBits(PlayerInput.Triggers.Current));
		sb.Append(" old=").Append(TriggerBits(PlayerInput.Triggers.Old));
		sb.Append(" jp=").Append(TriggerBits(PlayerInput.Triggers.JustPressed));
		sb.Append(" jr=").Append(TriggerBits(PlayerInput.Triggers.JustReleased));
		return sb.ToString();
	}

	private static string TriggerBits(TriggersSet set)
	{
		var sb = new StringBuilder(PlayerInput.KnownTriggers.Count);
		// The trigger is read from KeyStatus, the table every TriggersSet property reads. A property lookup by name is not
		// enough: DpadMouseSnap1 reads KeyStatus["DpadSnap1"] and has no property called DpadSnap1 (TriggersSet.cs 583-591).
		// A name missing from the table prints 'x', so a gap shows as a mismatch.
		foreach (string name in PlayerInput.KnownTriggers)
		{
			bool value;
			if (!set.KeyStatus.TryGetValue(name, out value))
			{
				sb.Append('x');
				continue;
			}
			sb.Append(value ? '1' : '0');
		}
		return sb.ToString();
	}

	private static string NamesField(List<string> names) => names.Count == 0 ? "-" : string.Join(",", names);

	private static string F3(float v) => v.ToString("F3", CultureInfo.InvariantCulture);

	// Mirrors trs_input::replay::parse_script (the same header, 15 columns, tick order and value ranges).
	private static List<ScriptTick> ReadScript(string path)
	{
		const string header = "tick\tfocus\tkeys\tmouse_x\tmouse_y\twheel\tbuttons\tpad\tpad_buttons\tlx\tly\trx\try\tlt\trt";
		var ticks = new List<ScriptTick>();
		bool headerSeen = false;
		int lineNo = 0;
		foreach (string raw in File.ReadAllLines(path))
		{
			lineNo++;
			string line = raw.TrimEnd('\r');
			if (line.Trim().Length == 0 || line.StartsWith("#", StringComparison.Ordinal)) continue;
			if (!headerSeen)
			{
				if (line != header) throw new InvalidDataException("bad header in " + path);
				headerSeen = true;
				continue;
			}
			string[] c = line.Split('\t');
			if (c.Length != 15) throw new InvalidDataException("line " + lineNo + ": expected 15 columns");
			var t = new ScriptTick();
			t.Tick = int.Parse(c[0], CultureInfo.InvariantCulture);
			if (t.Tick != ticks.Count) throw new InvalidDataException("line " + lineNo + ": tick " + t.Tick + " where " + ticks.Count + " was expected");
			t.Focus = Flag(c[1], lineNo);
			foreach (string k in Names(c[2])) t.Keys.Add((Keys)Enum.Parse(typeof(Keys), k));
			t.MouseX = int.Parse(c[3], CultureInfo.InvariantCulture);
			t.MouseY = int.Parse(c[4], CultureInfo.InvariantCulture);
			t.Wheel = int.Parse(c[5], CultureInfo.InvariantCulture);
			if (c[6].Length != 5) throw new InvalidDataException("line " + lineNo + ": buttons must be 5 characters");
			for (int i = 0; i < 5; i++) t.Buttons[i] = Flag(c[6][i].ToString(), lineNo);
			t.Pad = Flag(c[7], lineNo);
			foreach (string b in Names(c[8])) t.PadButtons.Add((Buttons)Enum.Parse(typeof(Buttons), b));
			for (int i = 0; i < 4; i++) t.Sticks[i] = float.Parse(c[9 + i], CultureInfo.InvariantCulture);
			for (int i = 0; i < 2; i++) t.Triggers[i] = float.Parse(c[13 + i], CultureInfo.InvariantCulture);
			ticks.Add(t);
		}
		if (!headerSeen) throw new InvalidDataException("no header in " + path);
		return ticks;
	}

	private static bool Flag(string s, int lineNo)
	{
		if (s == "0") return false;
		if (s == "1") return true;
		throw new InvalidDataException("line " + lineNo + ": expected 0 or 1, found " + s);
	}

	private static IEnumerable<string> Names(string s)
	{
		if (s == "-") return Array.Empty<string>();
		return s.Split(',');
	}
}
