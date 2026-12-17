// Plan 71, probe pass E2 (2026-12-17): vanilla behaviour dumps for the lock-on helper (9a7) and the float helper that
// the lock-on uses (Vector2.Normalize, measured by bit pattern). Not part of the game build: tools/build-probe-e2.sh
// compiles it with the host sources and makes it the entry point (-main). Run it in a scratch folder only (see the
// status section "Probe pass E2 status" in plans/71-input-layer.md for the recipe).
//
// Environment:
//   PROBE_E2=lockon   (default) the lock-on dump: 27 cases (3 layouts x 3 player positions x 3 modes), 10 steps each.
//   PROBE_E2=normalize the Vector2.Normalize and SafeNormalize bit dump over a fixed LCG sequence.
//   PROBE_E2=rebind   the scripted rebinding session (9d1): writes the profile dump per stage to stdout (R lines) and the
//                     saved file to INPUT_PROFILE_OUT (a path in the scratch folder; the save folder is ./save, fresh).
//
// The lock-on runs with the game's own LockOnHelper code. Only the world is a fixture: Terraria.Main.npc rows (200 slots, the
// same layout as Terraria.Main.maxNPCs), Terraria.Main.player[myPlayer], the mouse, an empty tile region (air, 0..255 x 0..95), and a
// light engine that returns white everywhere (LightingEngine is set by reflection; the lighting read is the fixture).
// Collision therefore sees an empty world: CanHit and CanHitLine are the real code on air.
//
// Output lines for the lock-on (one per step, the input-check.py form): tick=<n> case=<layout><pos>-<mode> step=<s>
//   enabled picked targets aimed can lifetime arrow three closest pred (float bits, hex) mx my exc
// Floats print as their IEEE-754 bit pattern in hex (8 digits), so the comparison is exact.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.GameContent;
using Terraria.Initializers;
using Terraria.GameInput;
using Terraria.Graphics.Light;
using Terraria.IO;

namespace Terraria.PortDiag;

public static class ProbeE2Program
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
		RunSelected();
	}

	// Separate method: the JIT loads Main when it compiles a method that uses it, so this runs after the resolver is set.
	[System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining)]
	private static void RunSelected()
	{
		string which = Environment.GetEnvironmentVariable("PROBE_E2") ?? "lockon";
		using (var game = new DrawProbeGame())
		{
			if (which == "normalize")
			{
				RunNormalize();
			}
			else if (which == "rebind")
			{
				RunRebind();
			}
			else
			{
				RunLockOn();
			}
		}
	}

	// ---------------------------------------------------------------- lock-on

	private static readonly string[] LayoutNames = { "A", "B", "C" };
	private static readonly string[] ModeNames = { "FocusTarget", "TargetClosest", "ThreeDS" };
	private static readonly Vector2[] PlayerCentres = { new Vector2(400f, 300f), new Vector2(200f, 500f), new Vector2(800f, 150f) };

	private static void RunLockOn()
	{
		// The lighting read: a white engine (the fixture), installed where Lighting reads its engine.
		FieldInfo engineField = typeof(Lighting).GetField("_activeEngine", BindingFlags.NonPublic | BindingFlags.Static);
		engineField.SetValue(null, new WhiteLightEngine());
		// Empty tile region: air tiles, so the collision walks see no solid tile.
		for (int x = 0; x < 256; x++)
		{
			for (int y = 0; y < 96; y++)
			{
				Terraria.Main.tile[x, y] = new Tile();
			}
		}
		Terraria.Main.screenHeight = 600;
		Terraria.Main.screenPosition = Vector2.Zero;
		Terraria.Main.gameMenu = false;
		Terraria.Main.myPlayer = 0;

		int tick = 0;
		for (int layout = 0; layout < 3; layout++)
		{
			for (int pos = 0; pos < 3; pos++)
			{
				for (int mode = 0; mode < 3; mode++)
				{
					string label = LayoutNames[layout] + (pos + 1) + "-" + ModeNames[mode];
					SetupCase(layout, pos);
					ResetLockOnStatics();
					LockOnHelper.UseMode = (LockOnHelper.LockOnMode)mode;
					LockOnHelper.ForceUsability = true;
					Terraria.Main.mouseX = 600;
					Terraria.Main.mouseY = 300;
					PlayerInput.MouseX = 600;
					PlayerInput.MouseY = 300;
					PlayerInput.WritingText = false;

					// 1. press: JustPressed and Current both set for the tick, then Update.
					tick++;
					SetLockOnTriggers(true, true);
					RunStep(tick, label, "press", () => LockOnHelper.Update());
					SetLockOnTriggers(false, false);

					// 2. SetUP and 3. SetDOWN (the mouse override and its restore).
					tick++;
					RunStep(tick, label, "setup", () => LockOnHelper.SetUP());
					tick++;
					RunStep(tick, label, "down", () => LockOnHelper.SetDOWN());

					// 4. hold (Current only), 5. release.
					tick++;
					SetLockOnTriggers(false, true);
					RunStep(tick, label, "hold", () => LockOnHelper.Update());
					tick++;
					SetLockOnTriggers(false, false);
					RunStep(tick, label, "release", () => LockOnHelper.Update());

					// 6. a second press (cycle or toggle), 7. SetUP and SetDOWN again.
					tick++;
					SetLockOnTriggers(true, true);
					RunStep(tick, label, "press2", () => LockOnHelper.Update());
					SetLockOnTriggers(false, false);
					tick++;
					RunStep(tick, label, "setup2", () => LockOnHelper.SetUP());
					tick++;
					RunStep(tick, label, "down2", () => LockOnHelper.SetDOWN());

					// 8. Toggle(forceOff: true), 9. Toggle() (the TargetClosest and ThreeDS paths of the API).
					tick++;
					RunStep(tick, label, "toggle_off", () => LockOnHelper.Toggle(forceOff: true));
					tick++;
					RunStep(tick, label, "toggle_on", () => LockOnHelper.Toggle(forceOff: false));
				}
			}
		}
	}

	private static void RunStep(int tick, string label, string step, Action action)
	{
		string exc = "0";
		try
		{
			action();
		}
		catch (Exception e)
		{
			exc = e.GetType().Name;
		}
		DumpState(tick, label, step, exc);
	}

	private static void SetLockOnTriggers(bool justPressed, bool current)
	{
		PlayerInput.Triggers.JustPressed.LockOn = justPressed;
		PlayerInput.Triggers.Current.LockOn = current;
	}

	private static void DumpState(int tick, string label, string step, string exc)
	{
		int picked = (int)GetLockOnStatic("_pickedTarget");
		List<int> targets = (List<int>)GetLockOnStatic("_targets");
		int aimed = -1;
		if (picked != -1 && targets.Count >= 1)
		{
			aimed = targets[picked];
		}
		Vector2 pred = LockOnHelper.PredictedPosition;
		string targetText = targets.Count == 0 ? "-" : string.Join(",", targets);
		Console.WriteLine(
			"tick=" + tick
			+ " case=" + label
			+ " step=" + step
			+ " enabled=" + (LockOnHelper.Enabled ? 1 : 0)
			+ " picked=" + picked
			+ " targets=" + targetText
			+ " aimed=" + aimed
			+ " can=" + ((bool)GetLockOnStatic("_canLockOn") ? 1 : 0)
			+ " lifetime=" + (int)GetLockOnStatic("_lifeTimeCounter")
			+ " arrow=" + (int)GetLockOnStatic("_lifeTimeArrowDisplay")
			+ " three=" + (int)GetLockOnStatic("_threeDSTarget")
			+ " closest=" + (int)GetLockOnStatic("_targetClosestTarget")
			+ " pred=" + Bits(pred.X) + "," + Bits(pred.Y)
			+ " mx=" + Terraria.Main.mouseX
			+ " my=" + Terraria.Main.mouseY
			+ " exc=" + exc);
	}

	private static string Bits(float value)
	{
		return ((uint)BitConverter.SingleToInt32Bits(value)).ToString("x8");
	}

	private static void SetupCase(int layout, int pos)
	{
		// Terraria.Main.npc: 200 rows (Terraria.Main.maxNPCs), inactive unless a layout fills them.
		for (int i = 0; i < Terraria.Main.npc.Length; i++)
		{
			Terraria.Main.npc[i] = new NPC();
		}
		Vector2[] centres;
		switch (layout)
		{
			case 0:
				centres = new[] { new Vector2(500f, 300f), new Vector2(720f, 300f), new Vector2(900f, 300f) };
				for (int i = 0; i < centres.Length; i++) FillNpc(i, centres[i]);
				break;
			case 1:
				centres = new[] { new Vector2(560f, 300f), new Vector2(600f, 200f), new Vector2(300f, 450f) };
				for (int i = 0; i < centres.Length; i++) FillNpc(i, centres[i]);
				break;
			default:
				// Town NPC (0), valid (1), dead (2), out of range (3), valid (4).
				FillNpc(0, new Vector2(600f, 310f));
				Terraria.Main.npc[0].townNPC = true;
				FillNpc(1, new Vector2(650f, 300f));
				FillNpc(2, new Vector2(100f, 300f));
				Terraria.Main.npc[2].life = 0;
				FillNpc(3, new Vector2(3000f, 300f));
				FillNpc(4, new Vector2(560f, 380f));
				break;
		}

		Player player = new Player();
		player.width = 20;
		player.height = 42;
		player.position = PlayerCentres[pos] - new Vector2(10f, 21f);
		player.gravDir = 1f;
		player.dead = false;
		Terraria.Main.player[Terraria.Main.myPlayer] = player;
	}

	private static void FillNpc(int index, Vector2 centre)
	{
		NPC npc = Terraria.Main.npc[index];
		npc.active = true;
		npc.life = 100;
		npc.width = 20;
		npc.height = 20;
		npc.position = centre - new Vector2(10f, 10f);
		npc.velocity = Vector2.Zero;
	}

	private static void ResetLockOnStatics()
	{
		SetLockOnStatic("_enabled", false);
		SetLockOnStatic("_canLockOn", false);
		SetLockOnStatic("_targets", new List<int>());
		SetLockOnStatic("_pickedTarget", 0);
		SetLockOnStatic("_lifeTimeCounter", 0);
		SetLockOnStatic("_lifeTimeArrowDisplay", 0);
		SetLockOnStatic("_threeDSTarget", -1);
		SetLockOnStatic("_targetClosestTarget", -1);
	}

	private static object GetLockOnStatic(string name)
	{
		return typeof(LockOnHelper).GetField(name, BindingFlags.NonPublic | BindingFlags.Static).GetValue(null);
	}

	private static void SetLockOnStatic(string name, object value)
	{
		typeof(LockOnHelper).GetField(name, BindingFlags.NonPublic | BindingFlags.Static).SetValue(null, value);
	}

	// A light engine that is white everywhere (the lighting fixture).
	private sealed class WhiteLightEngine : ILightingEngine
	{
		public void Rebuild() { }
		public void AddLight(int x, int y, Vector3 color) { }
		public void ProcessArea(Rectangle area) { }
		public Vector3 GetColor(int x, int y) { return Vector3.One; }
		public void Clear() { }
	}

	// ---------------------------------------------------------------- rebinding (9d1)

	private static void RunRebind()
	{
		string save = Path.Combine(Environment.CurrentDirectory, "save");
		Directory.CreateDirectory(save);
		string saved = Environment.GetEnvironmentVariable("INPUT_PROFILE_OUT");
		// The chroma painter: the rebinding calls CollectBoundKeys; its SDK is not started here, only its key table is set.
		// The chroma engine (ReLogic) is not started by the probe's Main (Main.cs 10809); a plain instance takes the bind calls.
		Terraria.Main.Chroma = new ReLogic.Peripherals.RGB.ChromaEngine();
		Terraria.Main.ChromaPainter = new ChromaHotkeyPainter();
		Terraria.Main.InputProfiles = new Preferences(Path.Combine(save, "input profiles.json"));
		PlayerInput.Initialize();
		// The UI link pages (CurrentPoint reads Pages[CurrentPage] in the rebinding checks): vanilla's own registration.
		Terraria.Initializers.UILinksInitializer.Load();
		DumpRebind("init");

		// listen, press
		PlayerInput.ListenFor("Jump", InputMode.Keyboard);
		DumpRebind("listen");
		CheckKeyboard("A");
		DumpRebind("bind-A");

		// conflict: Inventory takes the key A that Jump holds (FixDerpedRebinds only resolves the three of its list)
		PlayerInput.ListenFor("Inventory", InputMode.Keyboard);
		CheckKeyboard("A");
		DumpRebind("conflict-A");

		// Escape: the listen is ended without a key; the next press is not captured
		PlayerInput.ListenFor(null, InputMode.Keyboard);
		CheckKeyboard("B");
		DumpRebind("escape-B");

		// reset to defaults for the Keyboard group (each trigger of the mode, in KeyStatus order)
		KeyConfiguration keyboard = PlayerInput.CurrentProfile.InputModes[InputMode.Keyboard];
		foreach (string trigger in keyboard.KeyStatus.Keys.ToList())
		{
			typeof(PlayerInput).GetMethod("ResetKeyBinding", BindingFlags.NonPublic | BindingFlags.Static)
				.Invoke(null, new object[] { InputMode.Keyboard, trigger });
		}
		DumpRebind("reset-keyboard");

		// profile switch and a bind in the other profile
		string first = PlayerInput.CurrentProfile.Name;
		string other = PlayerInput.Profiles.Keys.First(k => k != first);
		PlayerInput.SetSelectedProfile(other);
		DumpRebind("switch");
		PlayerInput.ListenFor("Jump", InputMode.Keyboard);
		CheckKeyboard("Q");
		DumpRebind("switch-bind-Q");
		PlayerInput.SetSelectedProfile(first);
		DumpRebind("switch-back");

		// deadzone sliders (the float fields of the current profile) and two toggles
		PlayerInput.CurrentProfile.LeftThumbstickDeadzoneX = 0.33f;
		PlayerInput.CurrentProfile.TriggersDeadzone = 0.5f;
		DumpRebind("deadzone");
		PlayerInput.CurrentProfile.HotbarRadialHoldTimeRequired = -1;
		PlayerInput.CurrentProfile.AllowEditing = false;
		DumpRebind("toggles");

		PlayerInput.Save();
		if (!string.IsNullOrEmpty(saved))
		{
			File.Copy(Path.Combine(save, "input profiles.json"), saved, true);
		}
		// Load the saved copy back and dump what it reads.
		Terraria.Main.InputProfiles = new Preferences(Path.Combine(save, "input profiles.json"));
		PlayerInput.Load();
		DumpRebind("reload");
	}

	private static void CheckKeyboard(string key)
	{
		typeof(PlayerInput).GetMethod("CheckRebindingProcessKeyboard", BindingFlags.NonPublic | BindingFlags.Static)
			.Invoke(null, new object[] { key });
	}

	// One block per stage: R lines for every binding of every profile in the fixed mode order, then the selection, the
	// listen state, the navigator lock, the blocked key and the float and bool fields the session writes.
	private static void DumpRebind(string stage)
	{
		InputMode[] modes = { InputMode.Keyboard, InputMode.KeyboardUI, InputMode.Mouse, InputMode.XBoxGamepad, InputMode.XBoxGamepadUI };
		foreach (KeyValuePair<string, PlayerInputProfile> p in PlayerInput.Profiles)
		{
			foreach (InputMode mode in modes)
			{
				if (!p.Value.InputModes.ContainsKey(mode))
				{
					continue;
				}
				foreach (KeyValuePair<string, List<string>> trigger in p.Value.InputModes[mode].KeyStatus)
				{
					string names = trigger.Value.Count == 0 ? "-" : string.Join(",", trigger.Value);
					Console.WriteLine("R\t" + stage + "\tBIND\t" + p.Key + "\t" + (int)mode + "\t" + trigger.Key + "\t" + names);
				}
			}
			Console.WriteLine("R\t" + stage + "\tFIELD\t" + p.Key + "\tTriggersDeadzone\t" + Bits(p.Value.TriggersDeadzone)
				+ "\tLeftThumbstickDeadzoneX\t" + Bits(p.Value.LeftThumbstickDeadzoneX)
				+ "\tHotbarRadialHoldTimeRequired\t" + p.Value.HotbarRadialHoldTimeRequired
				+ "\tAllowEditing\t" + (p.Value.AllowEditing ? 1 : 0));
		}
		string listening = (string)typeof(PlayerInput).GetField("_listeningTrigger", BindingFlags.NonPublic | BindingFlags.Static).GetValue(null);
		InputMode listeningMode = (InputMode)typeof(PlayerInput).GetField("_listeningInputMode", BindingFlags.NonPublic | BindingFlags.Static).GetValue(null);
		Console.WriteLine("R\t" + stage + "\tSEL\t" + PlayerInput.CurrentProfile.Name);
		Console.WriteLine("R\t" + stage + "\tLISTEN\t" + (listening ?? "-") + "\t" + (int)listeningMode);
		Console.WriteLine("R\t" + stage + "\tLOCK\t" + PlayerInput.NavigatorRebindingLock);
		Console.WriteLine("R\t" + stage + "\tBLOCKKEY\t" + Terraria.Main.blockKey);
	}

	// ---------------------------------------------------------------- Vector2.Normalize

	// The inputs: a 32-bit LCG (state = state * 1103515245 + 12345, unsigned), each component = (state >> 8) / 2^24 * 4000
	// - 2000 in single precision, two components per vector. The Rust side (probe_e2.rs) builds the same sequence.
	private static void RunNormalize()
	{
		uint state = 12345u;
		for (int i = 0; i < 20000; i++)
		{
			state = unchecked(state * 1103515245u + 12345u);
			float x = (float)((state >> 8) & 0xFFFFFFu) / 16777216f * 4000f - 2000f;
			state = unchecked(state * 1103515245u + 12345u);
			float y = (float)((state >> 8) & 0xFFFFFFu) / 16777216f * 4000f - 2000f;
			Vector2 v = new Vector2(x, y);
			Vector2 n = Vector2.Normalize(v);
			Vector2 s = Utils.SafeNormalize(v, Vector2.Zero);
			Console.WriteLine("NORM " + i + " in=" + Bits(x) + "," + Bits(y) + " normalize=" + Bits(n.X) + "," + Bits(n.Y) + " safe=" + Bits(s.X) + "," + Bits(s.Y));
		}
		// Zero and the exact-length cases.
		Vector2[] special = { Vector2.Zero, new Vector2(3f, 4f), new Vector2(0f, -1f), new Vector2(1e-20f, 0f) };
		for (int i = 0; i < special.Length; i++)
		{
			Vector2 n = Vector2.Normalize(special[i]);
			Vector2 s = Utils.SafeNormalize(special[i], Vector2.Zero);
			Console.WriteLine("NORMS " + i + " in=" + Bits(special[i].X) + "," + Bits(special[i].Y) + " normalize=" + Bits(n.X) + "," + Bits(n.Y) + " safe=" + Bits(s.X) + "," + Bits(s.Y));
		}
	}
}
