using System;
using System.Collections.Generic;
using System.Reflection;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// ABI 42 unit 47 (plans/61): MINECART_SWEEP=1 compares pristine Minecart with the native port
// (rust/crates/terraria_rs/src/player/minecart.rs): the generated track tables against Minecart's private statics after
// Initialize, then, over random track layouts built in the oracle's world copy (a box in the sky, never saved), every
// function case by case: TrackCollision (the BitsByte, the ref arguments, the landing delegate count), TrackRotation,
// GetOnTrack / OnTrack, FrameTrack (pound and not; the frames it writes and its return value, the tile restored after).
// The managed side gets counting delegates, so no dust, sound or Main.rand draw happens. Opt-in: the run's hash changes.
internal static unsafe class MinecartSweep
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_minecart_table_value(int kind, int a, int b, out int value);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_minecart_track_collision(float* io, int w, int h, int followDown, int followUp, int fallStart, int trackOnly, float* settings, float defaultGravity, int* outInts);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_minecart_track_rotation(float* io, int w, int h, int followDown, int followUp, float* settings, float defaultGravity);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_minecart_get_on_track(int tileX, int tileY, float* io, int w, int h, float* settings, out int ok, out int on);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_minecart_frame_track(int i, int j, int pound, int mute, int* output);

	private const int BoxW = 48, BoxH = 16, Layouts = 24, CasesPerLayout = 400;
	private static int _cases, _mismatches;
	// Coverage: TrackCollision results per BitsByte bit, landings, throws; GetOnTrack hits; FrameTrack frame changes.
	private static readonly int[] _bitSeen = new int[8];
	private static int _landed, _threw, _onTrackHits, _frameChanged, _frameTrue;
	private static readonly List<string> _first = new List<string>();

	private static void Miss(string what)
	{
		_mismatches++;
		if (_first.Count < 12) _first.Add(what);
	}

	/// Set by the start-up check; the sweep runs at the first top-level player entry with the world loaded (spawn set).
	internal static bool Pending;
	/// MINECART_SWEEP_NEGATIVE=1: the native answers are nudged (positions + 1/64, frames + 1) to show the check fails.
	private static readonly bool Negative = Environment.GetEnvironmentVariable("MINECART_SWEEP_NEGATIVE") == "1";

	internal static void RunWhenReady()
	{
		if (Main.spawnTileX <= 0 || Main.spawnTileY <= 0) return;
		Pending = false;
		Run();
	}

	internal static void Run()
	{
		try { Tables(); Behaviour(); }
		catch (Exception e) { Miss("sweep threw " + e.GetType().Name + ": " + e.Message + " at " + e.StackTrace?.Split((char)10)[0]?.Trim()); }
		Console.WriteLine("[MINECART] sweep: cases " + _cases + ", mismatches " + _mismatches + (_first.Count == 0 ? "" : "; first: " + string.Join(" | ", _first)));
		Console.WriteLine("[MINECART] coverage: bits(onTrack,bumper,ramp,plate,boostL,boostR)=" + string.Join(",", _bitSeen[0], _bitSeen[1], _bitSeen[2], _bitSeen[3], _bitSeen[4], _bitSeen[5])
			+ " landed=" + _landed + " threw=" + _threw + " getOnTrack=" + _onTrackHits + " frameTrue=" + _frameTrue + " frameChanged=" + _frameChanged);
	}

	private static T Static<T>(string name) => (T)typeof(Minecart).GetField(name, BindingFlags.Static | BindingFlags.NonPublic).GetValue(null);

	private static void Check(int kind, int a, int b, int managed, string what)
	{
		_cases++;
		if (trs_minecart_table_value(kind, a, b, out int native) != 0 || native != managed) Miss(what + "[" + a + "," + b + "] managed " + managed);
	}

	private static void Tables()
	{
		int[] left = Static<int[]>("_leftSideConnection"), right = Static<int[]>("_rightSideConnection"), type = Static<int[]>("_trackType");
		bool[] boost = Static<bool[]>("_boostLeft");
		int[][] height = Static<int[][]>("_tileHeight"), options = Static<int[][]>("_trackSwitchOptions");
		for (int f = 0; f < left.Length; f++)
		{
			Check(0, f, 0, left[f], "left"); Check(1, f, 0, right[f], "right"); Check(2, f, 0, type[f], "type"); Check(3, f, 0, boost[f] ? 1 : 0, "boostLeft");
			for (int k = 0; k < 8; k++) Check(4, f, k, height[f][k], "height");
		}
		for (int m = 0; m < 64; m++)
		{
			Check(5, m, 0, options[m] == null ? -1 : options[m].Length, "switchLength");
			if (options[m] != null) for (int k = 0; k < options[m].Length; k++) Check(6, m, k, options[m][k], "switch");
		}
		Check(7, 0, 0, Static<short>("_firstPressureFrame"), "firstPressure");
		Check(7, 1, 0, Static<short>("_firstLeftBoostFrame"), "firstLeftBoost");
		Check(7, 2, 0, Static<short>("_firstRightBoostFrame"), "firstRightBoost");
	}

	private static int _landings;

	private static void Behaviour()
	{
		// A box in the air above spawn, where the loaded world has tile objects (null slots are not written through).
		int x0 = Main.spawnTileX - BoxW / 2, y0 = Main.spawnTileY - 60;
		if (x0 < 10 || y0 < 10 || x0 + BoxW + 10 >= Main.maxTilesX || y0 + BoxH + 10 >= Main.maxTilesY || Main.tile == null)
			throw new InvalidOperationException("no room: spawn " + Main.spawnTileX + "," + Main.spawnTileY + " world " + Main.maxTilesX + "x" + Main.maxTilesY);
		for (int x = x0 - 2; x < x0 + BoxW + 2; x++)
			for (int y = y0 - 2; y < y0 + BoxH + 2; y++)
				if (Main.tile[x, y] == null) throw new InvalidOperationException("null tile at " + x + "," + y);
		Player probe = new Player();
		var delegates = new Mount.MountDelegatesData();
		delegates.MinecartLandingSound = (pl, pos, w, h) => _landings++;
		delegates.MinecartDust = v => { };
		delegates.MinecartJumpingSound = (pl, pos, w, h) => { };
		delegates.MinecartBumperSound = (pl, pos, w, h) => { };
		Minecart.Customization[] settings =
		{
			Minecart.Customization.Default,
			new Minecart.Customization { MinecartTextureWidth = 4f, MagnetOffset = new Vector2(2f, 21f), WheelOffset = new Vector2(4f, 0f) }, // roller skates
		};
		var rand = new Random(4747);
		for (int layout = 0; layout < Layouts; layout++)
		{
			List<Point> placed = BuildLayout(rand, x0, y0, layout);
			for (int c = 0; c < CasesPerLayout; c++)
			{
				Minecart.Customization s = settings[rand.Next(settings.Length)];
				probe.MinecartSettings = s;
				float* set = stackalloc float[5] { s.MinecartTextureWidth, s.WheelOffset.X, s.WheelOffset.Y, s.MagnetOffset.X, s.MagnetOffset.Y };
				int w = 20, h = new[] { 42, 52, 62, 14 }[rand.Next(4)];
				Vector2 pos = new Vector2((x0 + 2) * 16 + (float)rand.NextDouble() * (BoxW - 6) * 16, (y0 + 1) * 16 + (float)rand.NextDouble() * (BoxH - 6) * 16);
				if (rand.Next(4) == 0) pos = new Vector2((float)Math.Round(pos.X), (float)Math.Round(pos.Y));
				Vector2 vel = new Vector2(Component(rand), Component(rand));
				// Most cases ride: the cart snapped onto a random piece (pristine GetOnTrack), moving mostly sideways.
				if (placed.Count > 0 && rand.Next(10) < 7)
				{
					Point p = placed[rand.Next(placed.Count)];
					Vector2 snapped = new Vector2(p.X * 16 + rand.Next(16), p.Y * 16);
					if (Minecart.GetOnTrack(p.X, p.Y, ref snapped, w, h, s)) pos = snapped;
					vel = new Vector2((rand.Next(2) == 0 ? -1 : 1) * (0.5f + (float)rand.NextDouble() * 13.5f), rand.Next(3) == 0 ? (float)rand.NextDouble() * 1.5f : 0f);
				}
				Vector2 lastBoost = rand.Next(3) == 0 ? new Vector2(x0 + rand.Next(BoxW), y0 + rand.Next(BoxH)) : Vector2.Zero;
				bool down = rand.Next(3) == 0, up = rand.Next(3) == 0, trackOnly = rand.Next(4) == 0;
				int fallStart = (int)(pos.Y / 16f) - rand.Next(-2, 8);
				Collide(probe, delegates, set, pos, vel, lastBoost, w, h, down, up, fallStart, trackOnly);
				Rotate(probe, delegates, set, pos, w, h, down, up);
				OnTrack(set, x0 + rand.Next(BoxW), y0 + rand.Next(BoxH), pos, w, h, s);
			}
			for (int i = x0 + 1; i < x0 + BoxW - 1; i++)
				for (int j = y0 + 1; j < y0 + BoxH - 1; j++)
				{
					Frame(i, j, pound: false, mute: false);
					Frame(i, j, pound: true, mute: true);
				}
		}
	}

	private static float Component(Random rand)
	{
		switch (rand.Next(5))
		{
			case 0: return 0f;
			case 1: return (float)(rand.NextDouble() * 2 - 1);
			default: return (float)(rand.NextDouble() * 28 - 14);
		}
	}

	/// A random walk of track along the box (connected pieces, framed by pristine FrameTrack), some loose pieces, then a
	/// third of the pieces re-framed at random (any front frame, a back frame or none) so every height and end kind runs.
	private static List<Point> BuildLayout(Random rand, int x0, int y0, int layout)
	{
		for (int x = x0 - 2; x < x0 + BoxW + 2; x++)
			for (int y = y0 - 2; y < y0 + BoxH + 2; y++)
				Main.tile[x, y].ClearEverything();
		var placed = new List<Point>();
		int y1 = y0 + BoxH / 2;
		for (int x = x0 + 1; x < x0 + BoxW - 1; x++)
		{
			if (rand.Next(6) == 0) continue; // a gap
			y1 = Math.Max(y0 + 2, Math.Min(y0 + BoxH - 3, y1 + rand.Next(-1, 2)));
			Place(x, y1, placed);
			if (rand.Next(5) == 0) Place(x, y1 + rand.Next(-3, 4), placed);
		}
		for (int k = 0; k < 2; k++) foreach (Point p in placed) Minecart.FrameTrack(p.X, p.Y, pound: false);
		if (layout % 2 == 1)
			foreach (Point p in placed)
				if (rand.Next(3) == 0)
				{
					Tile t = Main.tile[p.X, p.Y];
					t.frameX = (short)rand.Next(36);
					t.frameY = (short)(rand.Next(3) == 0 ? -1 : rand.Next(36));
				}
		if (layout % 4 == 2)
			foreach (Point p in placed)
				if (rand.Next(4) == 0) Main.tile[p.X, p.Y].inActive(inActive: true);
		return placed;
	}

	private static void Place(int x, int y, List<Point> placed)
	{
		Tile t = Main.tile[x, y];
		t.ClearEverything();
		t.type = 314;
		t.active(active: true);
		t.frameX = 0;
		t.frameY = -1;
		placed.Add(new Point(x, y));
	}

	private static bool Same(float a, float b) => BitConverter.SingleToInt32Bits(a) == BitConverter.SingleToInt32Bits(b) || (float.IsNaN(a) && float.IsNaN(b)) || a == b;

	private static void Collide(Player probe, Mount.MountDelegatesData d, float* set, Vector2 pos, Vector2 vel, Vector2 lastBoost, int w, int h, bool down, bool up, int fallStart, bool trackOnly)
	{
		_cases++;
		Vector2 mp = pos, mv = vel, ml = lastBoost;
		_landings = 0;
		bool threw = false;
		BitsByte bits = default;
		try { bits = Minecart.TrackCollision(probe, ref mp, ref mv, ref ml, w, h, down, up, fallStart, trackOnly, d); }
		catch (Exception) { threw = true; _threw++; }
		for (int k = 0; k < 8; k++) if (!threw && bits[k]) _bitSeen[k]++;
		if (_landings > 0) _landed++;
		float* io = stackalloc float[6] { pos.X, pos.Y, vel.X, vel.Y, lastBoost.X, lastBoost.Y };
		int* outInts = stackalloc int[2];
		int status = trs_minecart_track_collision(io, w, h, down ? 1 : 0, up ? 1 : 0, fallStart, trackOnly ? 1 : 0, set, Player.defaultGravity, outInts);
		if (Negative) io[1] += 1f / 64f;
		if (threw || status != 0)
		{
			if (threw != (status != 0)) Miss("TrackCollision throw managed " + threw + " native " + status + " at " + pos + " v " + vel);
			return;
		}
		if ((byte)bits != outInts[0] || _landings != outInts[1] || !Same(mp.X, io[0]) || !Same(mp.Y, io[1]) || !Same(mv.X, io[2]) || !Same(mv.Y, io[3]) || !Same(ml.X, io[4]) || !Same(ml.Y, io[5]))
			Miss("TrackCollision at " + pos + " v " + vel + " lb " + lastBoost + " h " + h + (down ? " down" : "") + (up ? " up" : "") + (trackOnly ? " trackOnly" : "")
				+ ": managed " + (byte)bits + "/" + _landings + " " + mp + " " + mv + " " + ml + " native " + outInts[0] + "/" + outInts[1] + " (" + io[0] + ", " + io[1] + ") (" + io[2] + ", " + io[3] + ") (" + io[4] + ", " + io[5] + ")");
	}

	private static void Rotate(Player probe, Mount.MountDelegatesData d, float* set, Vector2 pos, int w, int h, bool down, bool up)
	{
		_cases++;
		float rotation = 0f, result = 0f;
		bool threw = false;
		try { result = Minecart.TrackRotation(probe, ref rotation, pos, w, h, down, up, d); }
		catch (Exception) { threw = true; }
		float* io = stackalloc float[2] { pos.X, pos.Y };
		int status = trs_minecart_track_rotation(io, w, h, down ? 1 : 0, up ? 1 : 0, set, Player.defaultGravity);
		if (threw || status != 0)
		{
			if (threw != (status != 0)) Miss("TrackRotation throw managed " + threw + " native " + status);
			return;
		}
		if (!Same(result, io[0]) || !Same(rotation, io[1])) Miss("TrackRotation at " + pos + ": managed " + result + "/" + rotation + " native " + io[0] + "/" + io[1]);
	}

	private static void OnTrack(float* set, int tx, int ty, Vector2 pos, int w, int h, Minecart.Customization s)
	{
		_cases++;
		Vector2 mp = pos;
		bool ok = false, on = false, threw = false;
		try { on = Minecart.OnTrack(pos, w, h, s); ok = Minecart.GetOnTrack(tx, ty, ref mp, w, h, s); }
		catch (Exception) { threw = true; }
		float* io = stackalloc float[2] { pos.X, pos.Y };
		int status = trs_minecart_get_on_track(tx, ty, io, w, h, set, out int nok, out int non);
		if (threw || status != 0)
		{
			if (threw != (status != 0)) Miss("GetOnTrack throw managed " + threw + " native " + status);
			return;
		}
		if (ok) _onTrackHits++;
		if (ok != (nok != 0) || on != (non != 0) || !Same(mp.X, io[0]) || !Same(mp.Y, io[1])) Miss("GetOnTrack " + tx + "," + ty + " from " + pos + ": managed " + ok + "/" + on + " " + mp + " native " + nok + "/" + non + " (" + io[0] + ", " + io[1] + ")");
	}

	private static void Frame(int i, int j, bool pound, bool mute)
	{
		_cases++;
		int* plan = stackalloc int[5];
		int status = trs_minecart_frame_track(i, j, pound ? 1 : 0, mute ? 1 : 0, plan);
		Tile t = Main.tile[i, j];
		short fx = t.frameX, fy = t.frameY;
		bool result = false, threw = false;
		try { result = Minecart.FrameTrack(i, j, pound, mute); }
		catch (Exception) { threw = true; }
		short nfx = t.frameX, nfy = t.frameY;
		if (result) _frameTrue++;
		if (nfx != fx || nfy != fy) _frameChanged++;
		t.frameX = fx; t.frameY = fy; // restore: the next case sees the layout
		if (threw || status != 0)
		{
			if (threw != (status != 0)) Miss("FrameTrack throw managed " + threw + " native " + status);
			return;
		}
		if (Negative) plan[2]++;
		short efx = plan[1] != 0 ? (short)plan[2] : fx, efy = plan[1] != 0 ? (short)plan[3] : fy;
		if (result != (plan[0] != 0) || nfx != efx || nfy != efy || plan[4] != 0)
			Miss("FrameTrack " + i + "," + j + (pound ? " pound" : "") + ": managed " + result + " " + nfx + "/" + nfy + " native " + plan[0] + " " + efx + "/" + efy + " kill " + plan[4]);
	}
}
