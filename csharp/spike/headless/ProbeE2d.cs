// Plan 71, probe pass E2d (2026-12-17): vanilla dump of the radials and the hotbar (9a8). Not part of the game build:
// tools/build-probe-e2d.sh compiles it with the host sources and makes ProbeE2dProgram.Main the entry point (csc -main).
// Run it in a scratch folder only (see "Probe pass E2d status" in plans/71-input-layer.md).
//
// The script is csharp/spike/headless/probe_e2d_script.txt (one line per tick; the same file the Rust side reads). Per tick:
//   1. the triggers of the script are set on PlayerInput.Triggers.Current and the JustPressed / JustReleased sets are derived
//      from the previous tick (only for the triggers the script can set);
//   2. PlayerInput.ScrollWheelDelta, the input mode, the sticks, Main's flags and the profile / settings values are set;
//   3. TriggersSet.CopyInto(player): the vanilla hotbar hold time and scroll cooldown counters (TriggersSet.cs 886-924);
//   4. the key block, the scroll gate and selectedItemState.Update() of Player.Update (Player.cs 25280-25411). The whole
//      Player.Update(0) cannot run here: CaptureManager.Instance (read at Player.cs 24409 and 25371) has a static constructor
//      that needs a graphics device. So the block is transcribed line for line over the vanilla members it calls
//      (DpadRadial, CircularRadial, QuicksRadial, selectedItemState.Select / Update) and HandleHotbarControls is the vanilla
//      private method, called by reflection. The transcription is the part of the probe that is not vanilla code.
//   5. the real ItemSlot.DrawRadialCircular and DrawRadialQuicks, called with a null SpriteBatch. Their first statement is
//      the opacity update; the call then throws at the first use of the batch (or of the unloaded textures). The opacity is
//      read after the throw; the exception is not part of the dump.
//
// Output: one line per tick, "tick=<n> sel=... exc=<name or 0>" (the Rust dump in probe_e2d.rs prints the same form).
// Floats print as IEEE-754 bit patterns in hex.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.GameContent;
using Terraria.GameInput;
using Terraria.Graphics.Light;
using Terraria.Initializers;
using Terraria.IO;
using Terraria.UI;

namespace Terraria.PortDiag;

public static class ProbeE2dProgram
{
	[STAThread]
	private static void Main()
	{
		string save = Path.Combine(Environment.CurrentDirectory, "save");
		Directory.CreateDirectory(save);
		Program.SavePath = save;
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
		RunProbe();
	}

	// Separate method: the JIT loads Main when it compiles a method that uses it, so this runs after the resolver is set.
	[System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining)]
	private static void RunProbe()
	{
		using (var game = new DrawProbeGame())
		{
			Run();
		}
	}

	private sealed class Tick
	{
		public bool[] Hot = new bool[10];
		public bool Plus, Minus, Dpad1, Dpad2, Dpad3, Dpad4, Circ, Quick, Gamepad, Inv, Chat, Ui, HairWindow;
		public int Wheel;
		public Vector2 StickRight, StickLeft;
	}

	private static readonly string[] TriggerNames =
	{
		"Hotbar1", "Hotbar2", "Hotbar3", "Hotbar4", "Hotbar5", "Hotbar6", "Hotbar7", "Hotbar8", "Hotbar9", "Hotbar10",
		"HotbarPlus", "HotbarMinus", "DpadRadial1", "DpadRadial2", "DpadRadial3", "DpadRadial4", "RadialHotbar", "RadialQuickbar",
	};

	private static void Run()
	{
		// Fixtures the probe needs but does not check: an air tile region, a white light engine (as ProbeE2).
		FieldInfo engineField = typeof(Lighting).GetField("_activeEngine", BindingFlags.NonPublic | BindingFlags.Static);
		engineField.SetValue(null, new WhiteLightEngine());
		for (int x = 0; x < 256; x++)
		{
			for (int y = 0; y < 96; y++)
			{
				Terraria.Main.tile[x, y] = new Tile();
			}
		}
		Terraria.Main.screenWidth = 800;
		Terraria.Main.screenHeight = 600;
		Terraria.Main.screenPosition = Vector2.Zero;
		Terraria.Main.gameMenu = false;
		Terraria.Main.myPlayer = 0;
		// The random source the game reads (DrawProbeGame.Initialize sets it; Player.Update uses it, e.g. Utils.NextFloat).
		if (Terraria.Main.rand == null) Terraria.Main.rand = new Terraria.Utilities.UnifiedRandom(20261217);

		// The input profiles (as the rebinding probe): chroma and the profile file in the scratch save folder.
		Terraria.Main.Chroma = new ReLogic.Peripherals.RGB.ChromaEngine();
		Terraria.Main.ChromaPainter = new ChromaHotkeyPainter();
		Terraria.Main.InputProfiles = new Preferences(Path.Combine(Environment.CurrentDirectory, "save", "input profiles.json"));
		PlayerInput.Initialize();
		UILinksInitializer.Load();

		// The fixture player: items in slots 0-9 (types 1-10), slot 12 (a non-air item 10 or more), the rest air.
		Player p = new Player();
		p.width = 20;
		p.height = 42;
		p.position = new Vector2(390f, 279f);
		p.gravDir = 1f;
		p.dead = false;
		for (int i = 0; i < p.inventory.Length; i++)
		{
			p.inventory[i] = new Item();
		}
		for (int i = 0; i < 10; i++)
		{
			p.inventory[i].type = i + 1;
			p.inventory[i].stack = 1;
		}
		p.inventory[12].type = 5;
		p.inventory[12].stack = 1;
		Terraria.Main.mouseItem = new Item();
		Terraria.Main.player[Terraria.Main.myPlayer] = p;
		// The radial bindings the script uses (the circular and quicks Update rewrites its bindings every tick).
		p.DpadRadial.Bindings = new[] { 3, -1, 12, -1 };
		p.CircularRadial.Bindings = new[] { 0, 1, 2, 3, 4, 5, 6, 7, 8, 9 };
		p.QuicksRadial.Bindings = new[] { -1, -1, -1, -1 };

		string[] lines = File.ReadAllLines(ScriptPath());
		Tick prev = null;
		int tickNo = 0;
		int reqValue = PlayerInput.CurrentProfile.HotbarRadialHoldTimeRequired;
		foreach (string raw in lines)
		{
			string line = raw.Trim();
			if (line.Length == 0 || line.StartsWith("#"))
			{
				continue;
			}
			Tick t = new Tick();
			foreach (string token in line.Split(' ', StringSplitOptions.RemoveEmptyEntries))
			{
				int eq = token.IndexOf('=');
				string key = token.Substring(0, eq);
				string value = token.Substring(eq + 1);
				switch (key)
				{
					case "hot":
						foreach (string n in value.Split(',', StringSplitOptions.RemoveEmptyEntries)) t.Hot[int.Parse(n, CultureInfo.InvariantCulture) - 1] = true;
						break;
					case "pm":
						t.Plus = value.Contains('+');
						t.Minus = value.Contains('-');
						break;
					case "wh": t.Wheel = int.Parse(value, CultureInfo.InvariantCulture); break;
					case "dp":
						foreach (string n in value.Split(',', StringSplitOptions.RemoveEmptyEntries))
						{
							int d = int.Parse(n, CultureInfo.InvariantCulture);
							if (d == 1) t.Dpad1 = true; else if (d == 2) t.Dpad2 = true; else if (d == 3) t.Dpad3 = true; else t.Dpad4 = true;
						}
						break;
					case "cir": t.Circ = value == "1"; break;
					case "qk": t.Quick = value == "1"; break;
					case "gp": t.Gamepad = value == "1"; break;
					case "sr": t.StickRight = ParseVec(value); break;
					case "sl": t.StickLeft = ParseVec(value); break;
					case "inv": t.Inv = value == "1"; break;
					case "chat": t.Chat = value == "1"; break;
					case "ui": t.Ui = value == "1"; break;
					case "hw": t.HairWindow = value == "1"; break;
					case "req": reqValue = int.Parse(value, CultureInfo.InvariantCulture); break;
					case "rs": PlayerInput.MiscSettingsTEMP.HotbarRadialShouldBeUsed = value == "1"; break;
					default: throw new InvalidOperationException("unknown token " + key);
				}
			}
			tickNo++;
			PlayerInput.CurrentProfile.HotbarRadialHoldTimeRequired = reqValue;
			ApplyTriggers(t, prev);
			PlayerInput.ScrollWheelDelta = t.Wheel;
			PlayerInput.CurrentInputMode = t.Gamepad ? InputMode.XBoxGamepad : InputMode.Mouse;
			PlayerInput.GamepadThumbstickRight = t.StickRight;
			PlayerInput.GamepadThumbstickLeft = t.StickLeft;
			Terraria.Main.playerInventory = t.Inv;
			Terraria.Main.drawingPlayerChat = t.Chat;
			Terraria.Main.inFancyUI = t.Ui;
			Terraria.Main.hairWindow = t.HairWindow;
			Terraria.Main.mapFullscreen = false;
			PlayerInput.Triggers.Current.CopyInto(p);

			string exc = "0";
			try
			{
				KeyBlockAndScroll(p);
			}
			catch (Exception e)
			{
				exc = e.GetType().Name;
				if (tickNo <= 2)
				{
					Console.Error.WriteLine("[e2d] block exc at tick " + tickNo + ": " + e);
				}
			}
			DumpTick(tickNo, p, exc);
			prev = t;
		}
		Console.WriteLine("[e2d] done ticks=" + tickNo);
	}

	private static string ScriptPath()
	{
		return Environment.GetEnvironmentVariable("PROBE_E2D_SCRIPT") ?? "probe_e2d_script.txt";
	}

	private static Vector2 ParseVec(string value)
	{
		string[] parts = value.Split(',');
		return new Vector2(float.Parse(parts[0], CultureInfo.InvariantCulture), float.Parse(parts[1], CultureInfo.InvariantCulture));
	}

	// The triggers of the script. JustPressed and JustReleased come from the previous tick (only for the set triggers).
	private static void ApplyTriggers(Tick t, Tick prev)
	{
		bool[] cur = Current(t);
		bool[] old = prev == null ? new bool[TriggerNames.Length] : Current(prev);
		TriggersSet c = PlayerInput.Triggers.Current;
		TriggersSet jp = PlayerInput.Triggers.JustPressed;
		TriggersSet jr = PlayerInput.Triggers.JustReleased;
		for (int i = 0; i < TriggerNames.Length; i++)
		{
			SetTrigger(c, i, cur[i]);
			SetTrigger(jp, i, cur[i] && !old[i]);
			SetTrigger(jr, i, !cur[i] && old[i]);
		}
	}

	private static bool[] Current(Tick t)
	{
		bool[] v = new bool[TriggerNames.Length];
		for (int i = 0; i < 10; i++) v[i] = t.Hot[i];
		v[10] = t.Plus;
		v[11] = t.Minus;
		v[12] = t.Dpad1;
		v[13] = t.Dpad2;
		v[14] = t.Dpad3;
		v[15] = t.Dpad4;
		v[16] = t.Circ;
		v[17] = t.Quick;
		return v;
	}

	private static void SetTrigger(TriggersSet set, int index, bool value)
	{
		switch (TriggerNames[index])
		{
			case "Hotbar1": set.Hotbar1 = value; break;
			case "Hotbar2": set.Hotbar2 = value; break;
			case "Hotbar3": set.Hotbar3 = value; break;
			case "Hotbar4": set.Hotbar4 = value; break;
			case "Hotbar5": set.Hotbar5 = value; break;
			case "Hotbar6": set.Hotbar6 = value; break;
			case "Hotbar7": set.Hotbar7 = value; break;
			case "Hotbar8": set.Hotbar8 = value; break;
			case "Hotbar9": set.Hotbar9 = value; break;
			case "Hotbar10": set.Hotbar10 = value; break;
			case "HotbarPlus": set.HotbarPlus = value; break;
			case "HotbarMinus": set.HotbarMinus = value; break;
			case "DpadRadial1": set.DpadRadial1 = value; break;
			case "DpadRadial2": set.DpadRadial2 = value; break;
			case "DpadRadial3": set.DpadRadial3 = value; break;
			case "DpadRadial4": set.DpadRadial4 = value; break;
			case "RadialHotbar": set.RadialHotbar = value; break;
			case "RadialQuickbar": set.RadialQuickbar = value; break;
		}
	}

	private static string Bits(float value)
	{
		return ((uint)BitConverter.SingleToInt32Bits(value)).ToString("x8");
	}

	// The quick radial action the key block would run (Player.cs 25318-25360): the binding, or -1 when no action fires.
	// The probe does not run the action (QuickMount, QuickHeal, QuickBuff, QuickMana); the Rust side compares the choice only.
	private static int quickFired = -1;

	// Transcription of Player.cs 25280-25411 over the vanilla members (see the header, item 4). Line numbers in the comments.
	private static void KeyBlockAndScroll(Player p)
	{
		quickFired = -1;
		if (!Terraria.Main.drawingPlayerChat && !Terraria.Main.editSign && !Terraria.Main.editChest) // 25281
		{
			TriggersSet c = PlayerInput.Triggers.Current;
			int num7 = -1;
			if (c.Hotbar1) num7 = 0; // 25287-25298
			if (c.Hotbar2) num7 = 1;
			if (c.Hotbar3) num7 = 2;
			if (c.Hotbar4) num7 = 3;
			if (c.Hotbar5) num7 = 4;
			if (c.Hotbar6) num7 = 5;
			if (c.Hotbar7) num7 = 6;
			if (c.Hotbar8) num7 = 7;
			if (c.Hotbar9) num7 = 8;
			if (c.Hotbar10) num7 = 9;
			p.DpadRadial.ChangeSelection(-1); // 25299-25305
			p.DpadRadial.Update();
			if (p.DpadRadial.SelectedBinding >= 0)
			{
				num7 = p.DpadRadial.SelectedItem;
			}
			p.CircularRadial.ChangeSelection(-1); // 25306-25317
			p.CircularRadial.Update();
			if (p.CircularRadial.SelectedBinding >= 0)
			{
				num7 = p.CircularRadial.SelectedItem;
			}
			else if (p.selectedItemState.LastNonOverridenSelection < 10)
			{
				p.CircularRadial.ChangeSelection(p.selectedItemState.LastNonOverridenSelection);
			}
			p.QuicksRadial.Update(); // 25318-25360 (the choice only; the action is not run)
			if (p.QuicksRadial.SelectedBinding != -1 && PlayerInput.Triggers.JustReleased.RadialQuickbar && !PlayerInput.MiscSettingsTEMP.HotbarRadialShouldBeUsed)
			{
				quickFired = p.QuicksRadial.SelectedBinding;
			}
			if (num7 == p.selectedItem && num7 >= 10 && !p.selectedItemState.HasActiveOverride) // 25362-25364
			{
				num7 = p.selectedItemState.Hotbar;
			}
			if (num7 >= 0) // 25366-25368
			{
				p.selectedItemState.Select(num7);
			}
		}
		// 25371: CaptureManager.Instance.Active is not read (it cannot be initialised here; the capture is never active).
		// 25372-25404: the map and the hair window (hover not transcribed: the script has no hair window line).
		if (Terraria.Main.hairWindow)
		{
			throw new NotSupportedException("hair window hover is not transcribed");
		}
		if (!Terraria.Main.mapFullscreen)
		{
			if (Terraria.Main.playerInventory)
			{
				// Main.DoScrollingInInventory() is not run: the inventory scroll is outside the hotbar state.
			}
			else
			{
				// HandleHotbarControls (Player.cs 32072), the vanilla private method.
				typeof(Player).GetMethod("HandleHotbarControls", BindingFlags.NonPublic | BindingFlags.Instance).Invoke(p, null);
			}
		}
		p.selectedItemState.Update(); // 25411
	}

	private static void DumpTick(int tickNo, Player p, string exc)
	{
		string opacityExc = "0";
		try
		{
			ItemSlot.DrawRadialCircular(null, Vector2.Zero, p.CircularRadial, p.inventory);
		}
		catch (Exception e)
		{
			opacityExc = e.GetType().Name;
		}
		try
		{
			ItemSlot.DrawRadialQuicks(null, Vector2.Zero);
		}
		catch (Exception)
		{
			// Expected at the batch use (see the header); the opacity is updated before it.
		}
		Console.Error.WriteLine("[e2d] tick " + tickNo + " circular draw exc=" + opacityExc);
		TriggersSet c = PlayerInput.Triggers.Current;
		Console.WriteLine(
			"tick=" + tickNo
			+ " sel=" + p.selectedItem
			+ " hot=" + p.selectedItemState.Hotbar
			+ " buf=" + (p.selectedItemState.HasBufferedChange ? 1 : 0)
			+ " ovr=" + (p.selectedItemState.HasActiveOverride ? 1 : 0)
			+ " lnos=" + p.selectedItemState.LastNonOverridenSelection
			+ " cd=" + c.HotbarScrollCD
			+ " hold=" + c.HotbarHoldTime
			+ " rs=" + (PlayerInput.MiscSettingsTEMP.HotbarRadialShouldBeUsed ? 1 : 0)
			+ " dpad=" + p.DpadRadial.SelectedBinding + "/" + p.DpadRadial.SelectedItem
			+ " circ=" + p.CircularRadial.SelectedBinding + "/" + p.CircularRadial.SelectedItem
			+ " quick=" + p.QuicksRadial.SelectedBinding
			+ " cop=" + Bits(ItemSlot.CircularRadialOpacity)
			+ " qa=" + (quickFired == -1 ? "-" : quickFired.ToString(CultureInfo.InvariantCulture))
			+ " qop=" + Bits(ItemSlot.QuicksRadialOpacity)
			+ " exc=" + exc);
	}

	// A light engine that is white everywhere (the lighting fixture, as ProbeE2).
	private sealed class WhiteLightEngine : ILightingEngine
	{
		public void Rebuild() { }
		public void AddLight(int x, int y, Vector3 color) { }
		public void ProcessArea(Rectangle area) { }
		public Vector3 GetColor(int x, int y) { return Vector3.One; }
		public void Clear() { }
	}
}
