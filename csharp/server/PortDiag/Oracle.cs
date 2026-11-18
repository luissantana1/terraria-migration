// MIGRATION ORACLE (headless). A per-tick state hash for TerrariaServer.
//
// This is a deliberately smaller sibling of the client's Oracle.cs. The client version cannot
// produce a reproducible run: the draw path consumes the same `Main.rand` as the simulation, and
// the rate at which it does so is outside the game's control. Seven in-client fixes were tried and
// measured; all failed (LOG.md, "Step C (final)"). The server has no draw path at all -- the whole
// block is inside `if (!dedServ)` -- so the problem does not exist here rather than being
// suppressed.
//
// What is gone compared with the client version, and why:
//   - no input record/replay: a dedicated server has no local player, input arrives over the net
//   - no draw-phase sampling: there is no Draw
//   - no renderer readiness gate: there are no renderers
//   - no world entry: the server loads its world from the command line
//
// Env:
//   ORACLE_HASH=<path>   one line per update tick; unset, this file does nothing
//   ORACLE_TICKS=<n>     flush and exit 0 after n recorded ticks
//   ORACLE_RECT=x,y,w,h  the hashed tile rectangle (default 64x64 on spawn)
//   ORACLE_SETTLE=<n>    update ticks to let the world settle before pinning and recording
//   ORACLE_SEED=<n>      the pinned seed (default 12345)
using System;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Security.Cryptography;
using Terraria.DataStructures;
using Terraria.Utilities;

namespace Terraria.PortDiag;

public static class Oracle
{
	private const ulong FnvOffset = 14695981039346656037uL;

	private const ulong FnvPrime = 1099511628211uL;

	private static int _enabled = -1;

	private static StreamWriter _out;

	private static long _tick = -1L;
	/// Current oracle tick, for the plans/12 recorder (CopyCost.cs). Read only.
	public static long TickIndex => _tick;

	private static int _limit;

	private static int _settle;

	private static int _rectX, _rectY, _rectW, _rectH;

	private static FieldInfo _inext;

	private static int _force = -1;

	/// True when the server should simulate with no clients connected.
	///
	/// The dedicated server only calls Update() while `Netplay.HasFullyConnectedClients`
	/// (Main.cs:5871), so an empty server idles and records nothing. Forcing it is a HARNESS
	/// decision, in the same category as pinning seeds: it changes when the simulation runs, not
	/// what it computes, and both arms of any comparison run with it set.
	///
	/// Note the consequence for scope: with no players, anything gated on a nearby player --
	/// enemy spawning above all -- will not happen. The headless oracle therefore covers world
	/// simulation (liquids, tiles, time, existing NPCs), not player-driven behaviour.
	public static bool ForceUpdate()
	{
		if (_force == -1)
		{
			_force = (Environment.GetEnvironmentVariable("ORACLE_HASH") != null) ? 1 : 0;
		}
		return _force == 1;
	}

	/// Called once per update from Main.DoUpdate, before anything else runs.
	public static void Tick()
	{
		if (_enabled == 0)
		{
			return;
		}
		// The server has no menu, but it does spend its first updates loading; wait for a world.
		if (Main.worldName == null || Main.worldName.Length == 0 || Main.maxTilesX <= 0)
		{
			return;
		}
		if (_enabled == -1)
		{
			if (++_settle < Setting("ORACLE_SETTLE", 120))
			{
				return;
			}
			Init();
			if (_enabled == 0)
			{
				return;
			}
		}
		_tick++;
		Activity();
		Emit();
		if (WorldItemSnapshot.On)
		{
			WorldItemSnapshot.Tick(_tick);
		}
		if (_limit > 0 && _tick + 1 >= _limit)
		{
			Console.WriteLine("[ORACLE] " + (_tick + 1) + " ticks recorded, exiting");
			InputReport();
			LuckReport();
			CopyCost.Report();
			WorldItemSnapshot.Report();
			Rust.ReportShadow();
			Close();
			Environment.Exit(0);
		}
	}

	private static int Setting(string name, int fallback)
	{
		if (!int.TryParse(Environment.GetEnvironmentVariable(name), out var v) || v < 1)
		{
			return fallback;
		}
		return v;
	}

	private static void Init()
	{
		_enabled = 0;
		string path = Environment.GetEnvironmentVariable("ORACLE_HASH");
		if (string.IsNullOrEmpty(path))
		{
			return;
		}
		int.TryParse(Environment.GetEnvironmentVariable("ORACLE_TICKS"), out _limit);
		_rectX = Main.spawnTileX - 32;
		_rectY = Main.spawnTileY - 32;
		_rectW = 64;
		_rectH = 64;
		string rect = Environment.GetEnvironmentVariable("ORACLE_RECT");
		if (!string.IsNullOrEmpty(rect))
		{
			string[] parts = rect.Split(',');
			if (parts.Length == 4 && int.TryParse(parts[0], out var rx) && int.TryParse(parts[1], out var ry) && int.TryParse(parts[2], out var rw) && int.TryParse(parts[3], out var rh))
			{
				_rectX = rx;
				_rectY = ry;
				_rectW = rw;
				_rectH = rh;
			}
		}
		try
		{
			_out = new StreamWriter(path, append: false) { AutoFlush = false };
		}
		catch (Exception e)
		{
			Console.WriteLine("[ORACLE] disabled, cannot write " + path + ": " + e.Message);
			return;
		}
		PinRandom();
		// Bring the Rust bridge up once, where its log line lands beside the oracle header.
		Rust.Available();
		// plans/14: the WorldItem record layout must agree with rust/.../layout.rs before any tick runs.
		WorldItemLayout.Assert();
		if (WorldItemSnapshot.On)
		{
			WorldItemSnapshot.KnownValueTest();
		}
		DamageNPCsTakeSweep();
		DamagePlayersTakeSweep();
		KnockbackSweep();
		DamageVarSweep();
		AabbSweep();
		LineWidthSweep();
		TargetedBoundarySweep();
		LineCollision2Sweep();
		UnitSixSweep();
		PickSweep();
		_enabled = 1;
		Console.WriteLine("[ORACLE] recording to " + path + ", rect " + _rectX + "," + _rectY + "," + _rectW + "x" + _rectH + (_limit > 0 ? (", " + _limit + " ticks") : ""));
	}

	/// One-shot input sweep for `Main.CalculateDamagePlayersTake` (plans/02).
	///
	/// The recorded run never reaches this function: `Player.Hurt` is only called for a connected
	/// player, and the headless oracle has none. So the run cannot test it, and this sweep tests it
	/// directly, over every input the realistic range holds, before tick 0. It consumes no RNG and
	/// touches no tile, so the recorded run is unperturbed.
	///
	/// The difficulty is driven through `Main.GameMode` (the settable source behind `Main.Difficulty`),
	/// and the original value is restored and asserted before the sweep returns. Leaving the world in
	/// Expert would silently change every later run.
	///
	/// Each comparison goes through `Rust.CalculateDamagePlayersTake`, which logs mismatches to
	/// `SHADOW_OUT` exactly as the NPC wrapper does.

	/// Retrofit sweep for `Main.CalculateDamageNPCsTake`, replacement #1.
	///
	/// #1 was accepted on 24 in-situ calls and no sweep. The DamageVar round export later showed
	/// that exactly that bar passes a wrong port: swapping `round_ties_even` for `round` survived
	/// the shadow check, the in-situ check and a byte-identical live run, because neither in-situ
	/// call landed on a tie. So #1 was never shown correct over its input range -- only over the
	/// handful of values the schedule happens to produce, which are all `damage=12` against a
	/// couple of defenses.
	///
	/// This tests that claim rather than extending coverage. It runs before tick 0 like the others,
	/// so the recorded run is untouched.
	///
	/// The grid is chosen so the floor at 1.0 is crossed from both sides and half-defenses produce
	/// fractional results, since the original returns a double and the caller rounds later: an
	/// error that only shows at a fraction would otherwise hide.
	private static void DamageNPCsTakeSweep()
	{
		long callsBefore = Rust.Calls;
		long mismatchesBefore = Rust.Mismatches;
		// Defense sweeps odd values too, so `defense * 0.5` lands on a half and the result is
		// fractional rather than integral.
		for (int damage = 0; damage <= 300; damage++)
		{
			for (int defense = -20; defense <= 400; defense++)
			{
				double csharp = Main.CalculateDamageNPCsTake(damage, defense);
				// The call above already routes through Rust.CalculateDamageNPCsTake, which
				// compares and reports; nothing further to do with the value.
				_ = csharp;
			}
		}
		Console.WriteLine("[ORACLE] damage-NPCs-take sweep: " + (Rust.Calls - callsBefore) + " calls, " + (Rust.Mismatches - mismatchesBefore) + " mismatches");
	}

	private static void DamagePlayersTakeSweep()
	{
		const int Max = 200;
		int original = Main.GameMode;
		long callsBefore = Rust.Calls;
		long mismatchesBefore = Rust.Mismatches;
		try
		{
			for (int mode = 0; mode <= 2; mode++)
			{
				Main.GameMode = mode;
				// Setup check: the branch the sweep means to exercise must be the one the game takes.
				// If `getGoodWorld` or the override moves `Difficulty`, the sweep would silently test
				// the wrong branch, so stop instead.
				bool master = mode == 2;
				bool expert = mode >= 1;
				if (Main.masterMode != master || Main.expertMode != expert)
				{
					throw new InvalidOperationException("damage sweep cannot drive GameMode " + mode + ": masterMode=" + Main.masterMode + " expertMode=" + Main.expertMode);
				}
				for (int damage = 0; damage <= Max; damage++)
				{
					for (int defense = 0; defense <= Max; defense++)
					{
						Main.CalculateDamagePlayersTake(damage, defense);
					}
				}
			}
		}
		finally
		{
			Main.GameMode = original;
		}
		if (Main.GameMode != original)
		{
			throw new InvalidOperationException("damage sweep failed to restore GameMode: want " + original + ", got " + Main.GameMode);
		}
		long calls = Rust.Calls - callsBefore;
		long mismatches = Rust.Mismatches - mismatchesBefore;
		Console.WriteLine("[ORACLE] damage sweep: " + calls + " calls over difficulty 0-2, " + mismatches + " mismatches, GameMode restored to " + original);
	}

	/// One-shot input sweep for the knockback block (plans/03), run before tick 0.
	///
	/// The block lives in `NPC.ApplyKnockback`, which `StrikeNPC_Inner` calls with the same arguments
	/// it uses in play, so the sweep tests the code the game runs and not a copy of it. The method
	/// reads no RNG and writes only the velocity it is handed, so the recorded run is unperturbed.
	///
	/// The grid is chosen, not crossed blindly:
	///   - knockback values on both sides of every stage threshold (8, 10, 12, 14) and the cap (16)
	///   - resist 0 (the gate, which must make no call), 0.5, 1 and 2
	///   - every combination of crit, expert, noGravity and onFire2
	///   - hit direction -1, 0 and +1
	///   - damage and life pairs on both sides of the clamp test, including equality
	///   - NPC types 37 (the schedule's target) and 185 (the type-specific scale)
	///   - starting velocities of both signs, at zero, and past the clamp
	///
	/// Every comparison goes through `Rust.NpcKnockback`, so mismatches reach `SHADOW_OUT`. The call
	/// count is reported beside the mismatch count. A sweep with zero calls would prove nothing, so
	/// it throws rather than reporting success.
	/// MD5 of the compiled IL of `NPC.ApplyKnockback`, as lowercase hex. "missing" if the method is
	/// not found, which would mean the C# side is not the one this oracle was written against.
	private static string KnockbackBlockFingerprint()
	{
		MethodInfo method = typeof(NPC).GetMethod("ApplyKnockback", BindingFlags.Public | BindingFlags.Static);
		byte[] il = method?.GetMethodBody()?.GetILAsByteArray();
		if (il == null)
		{
			return "missing";
		}
		using MD5 md5 = MD5.Create();
		return BitConverter.ToString(md5.ComputeHash(il)).Replace("-", "").ToLowerInvariant();
	}

	private static void KnockbackSweep()
	{
		float[] knockbacks = { 0.5f, 3f, 7.9f, 8.5f, 9.5f, 10.5f, 11.5f, 12.5f, 13.5f, 14.5f, 16.5f, 25f, 60f };
		float[] resists = { 0f, 0.5f, 1f, 2f };
		int[] damages = { 4, 6, 12 };
		// 59 sits just below the expert product of damage 4 (4 * 15 = 60), so a wrong expert
		// multiplier flips the branch there. Without it, 14 and 15 agree at every life in the grid.
		int[] lifes = { 39, 59, 60, 120 };
		int[] types = { 37, 185 };
		int[] directions = { -1, 0, 1 };
		float[,] velocities = { { 0f, 0f }, { 2f, -1f }, { -2f, 1f }, { 5f, 0f }, { -5f, 0f } };
		// The C# half of every knockback comparison lives in NPC.cs, which is not tracked, so a run
		// log cannot otherwise say which C# it used. This fingerprints the compiled block: a mismatch
		// after a C# change then announces itself, instead of looking like a Rust bug. It hashes IL
		// rather than source, because the source is not available at runtime.
		Console.WriteLine("[ORACLE] knockback block IL md5 " + KnockbackBlockFingerprint());
		long callsBefore = Rust.Calls;
		long mismatchesBefore = Rust.Mismatches;
		long gateClosed = 0;
		foreach (float knockBack in knockbacks)
		{
			foreach (float resist in resists)
			{
				foreach (int damage in damages)
				{
					foreach (int life in lifes)
					{
						foreach (int type in types)
						{
							foreach (int direction in directions)
							{
								for (int v = 0; v < velocities.GetLength(0); v++)
								{
									for (int flags = 0; flags < 16; flags++)
									{
										Microsoft.Xna.Framework.Vector2 velocity = new Microsoft.Xna.Framework.Vector2(velocities[v, 0], velocities[v, 1]);
										long callsBeforeThis = Rust.Calls;
										NPC.ApplyKnockback(ref velocity, knockBack, resist, damage, (flags & 1) != 0, life, type, (flags & 2) != 0, (flags & 4) != 0, (flags & 8) != 0, direction);
										if (Rust.Calls == callsBeforeThis)
										{
											gateClosed++;
										}
									}
								}
							}
						}
					}
				}
			}
		}
		long calls = Rust.Calls - callsBefore;
		long mismatches = Rust.Mismatches - mismatchesBefore;
		if (calls == 0)
		{
			throw new InvalidOperationException("knockback sweep made no Rust calls; the bridge is not up, so nothing was compared");
		}
		// The gate, probed directly, including values that close it: zero, negative, and every
		// knockback and resist in the grid. This is the only place Rust sees a closed gate.
		long gateChecksBefore = Rust.GateChecks;
		long gateMismatchesBefore = Rust.GateMismatches;
		float[] gateKnockbacks = { -1f, 0f, 0.5f, 3f, 16.5f, 60f };
		float[] gateResists = { -1f, 0f, 0.5f, 1f, 2f };
		foreach (float knockBack in gateKnockbacks)
		{
			foreach (float resist in gateResists)
			{
				Rust.KnockbackGate(knockBack, resist, knockBack > 0f && resist > 0f);
			}
		}
		long gateChecks = Rust.GateChecks - gateChecksBefore;
		long gateMismatches = Rust.GateMismatches - gateMismatchesBefore;
		Console.WriteLine("[ORACLE] knockback sweep: " + calls + " calls, " + mismatches + " mismatches, " + gateClosed + " gate-closed combinations made no call; gate probe " + gateChecks + " checks, " + gateMismatches + " mismatches");
	}

	/// One-shot sweep of the two DamageVar exports (plans/04), run before tick 0.
	///
	/// It calls the C# arithmetic that the game runs (`Main.DamageVarScaleCSharp` and
	/// `Main.DamageVarRoundCSharp`) through the Rust wrappers. It does not call `Main.DamageVar`
	/// itself, because that draws from `Main.rand`, the one stream the whole game shares, and a sweep
	/// that drew from it would move every later number. So this sweep draws nothing.
	///
	/// The grid is chosen, not sampled. Scaling: every roll k in -15..=15, damage from 0 to 100 in
	/// steps of a quarter (so it has fractional values and exact halves), and a few large values.
	/// Rounding: the scaled results themselves, plus an explicit grid of exact ties at every half from
	/// -100 to 100, since ties are the only inputs where banker's and half-away rounding differ.
	private static void DamageVarSweep()
	{
		long scaleBefore = Rust.DamageVarScaleCalls;
		long roundBefore = Rust.DamageVarRoundCalls;
		long mismatchesBefore = Rust.Mismatches;
		var damages = new System.Collections.Generic.List<float>();
		for (int i = 0; i <= 400; i++)
		{
			damages.Add(i * 0.25f);
		}
		damages.AddRange(new float[] { 250.5f, 999.75f, 2000f, 12345.5f });
		for (int k = -15; k <= 15; k++)
		{
			foreach (float dmg in damages)
			{
				float num = Rust.DamageVarScale(dmg, k, Main.DamageVarScaleCSharp(dmg, k));
				Rust.DamageVarRound(num, Main.DamageVarRoundCSharp(num));
			}
		}
		for (int j = -200; j <= 200; j++)
		{
			float tie = j * 0.5f;
			Rust.DamageVarRound(tie, Main.DamageVarRoundCSharp(tie));
		}
		long scaleCalls = Rust.DamageVarScaleCalls - scaleBefore;
		long roundCalls = Rust.DamageVarRoundCalls - roundBefore;
		long mismatches = Rust.Mismatches - mismatchesBefore;
		if (scaleCalls == 0 || roundCalls == 0)
		{
			throw new InvalidOperationException("DamageVar sweep made no calls to one of its exports (scale " + scaleCalls + ", round " + roundCalls + "); the bridge is not up");
		}
		Console.WriteLine("[ORACLE] DamageVar sweep: scale " + scaleCalls + " calls, round " + roundCalls + " calls, " + mismatches + " mismatches");
	}

	/// swing_damage sweep (plans/10): the chain of `Player.GetPickaxeDamage` (Player.PickChainCSharp, PickChain) and the gate
	/// of `PickTile_DetermineDamage` (Player.PickGateCSharp, PickGate). Pure arithmetic on booleans: no tile, no state, no game RNG.
	///
	/// Every tile type 0..800 against a boundary list of pick powers on either side of each threshold, both getGoodWorld
	/// values, and 32 combinations of the eleven predicates from an own Random (seeded, not Main.rand). The C# reference is the
	/// comparison value, so a mismatch is a port disagreement. The sweep also requires every branch counter 37..65 and 67..70 to
	/// be reached, since a sweep that never reaches a branch proves nothing about it (66 is unused).
	private static void PickSweep()
	{
		long chainBefore = Rust.PickChainCalls;
		long gateBefore = Rust.PickGateCalls;
		long mismatchesBefore = Rust.Mismatches;
		int[] powers = { 0, 1, 49, 50, 54, 55, 64, 65, 99, 100, 109, 110, 149, 150, 199, 200, 209, 210, 500 };
		int[] nums = { -200, -1, 0, 1, 2, 35, 70, 99, 100, 101, 200, 1 << 30, int.MaxValue / 2 + 1, int.MaxValue, int.MinValue };
		var rng = new System.Random(20260717);
		for (int ty = 0; ty <= 800; ty++)
		{
			foreach (int pp in powers)
			{
				foreach (bool gw in new[] { false, true })
				{
					for (int c = 0; c < 32; c++)
					{
						int bits = rng.Next(1 << 11);
						bool noFail = (bits & 1) != 0, dungeon = (bits & 2) != 0, cloud = (bits & 4) != 0, rope = (bits & 8) != 0, infected = (bits & 16) != 0, below = (bits & 32) != 0, underworld = (bits & 64) != 0, outer = (bits & 128) != 0, f137Gate = (bits & 256) != 0, f137In = (bits & 512) != 0, walkZero = (bits & 1024) != 0;
						Rust.PickChain(ty, pp, gw, noFail, dungeon, cloud, rope, infected, below, underworld, outer, f137Gate, f137In, walkZero, Player.PickChainCSharp(ty, pp, gw, noFail, dungeon, cloud, rope, infected, below, underworld, outer, f137Gate, f137In, walkZero));
					}
				}
			}
		}
		foreach (int num in nums)
		{
			foreach (bool canKill in new[] { false, true })
			{
				foreach (bool gw in new[] { false, true })
				{
					Rust.PickGate(num, canKill, gw, Player.PickGateCSharp(num, canKill, gw));
				}
			}
		}
		long chainCalls = Rust.PickChainCalls - chainBefore;
		long gateCalls = Rust.PickGateCalls - gateBefore;
		long mismatches = Rust.Mismatches - mismatchesBefore;
		if (chainCalls == 0 || gateCalls == 0)
		{
			throw new InvalidOperationException("swing_damage sweep made no calls to one of its exports (chain " + chainCalls + ", gate " + gateCalls + "); the bridge is not up");
		}
		var unreached = new System.Collections.Generic.List<int>();
		for (int b = 37; b <= 70; b++)
		{
			if (b != 66 && Rust.HitCount(b) == 0)
			{
				unreached.Add(b);
			}
		}
		Console.WriteLine("[ORACLE] swing_damage sweep: chain " + chainCalls + " calls, gate " + gateCalls + " calls, " + mismatches + " mismatches, unreached branches: " + (unreached.Count == 0 ? "none" : string.Join(",", unreached)));
	}

	/// Tier 0 unit 1 sweep (plans/09): `Collision.CheckAABBvAABBCollision` (Collision.cs:186), arithmetic only.
	///
	/// The grid is a full cross of 6 positions and 5 dimensions per axis, so 810,000 cases. The values include
	/// zero dimensions, exactly touching boxes (p1 + d1 == p2, which the strict comparisons must reject), and
	/// negative dimensions. Each case is classified by the branch the decompiled comparisons take, using a separate
	/// evaluation of the same predicates, and the classification must agree with the returned value.
	/// Pure: no RNG, no tile, no state; the recorded run is unperturbed.
	private static void AabbSweep()
	{
		float[] pos = { 0f, 0.5f, 1f, 1.5f, 2f, 3f };
		float[] dim = { -1f, 0f, 0.5f, 1f, 2f };
		long callsBefore = Rust.AabbCalls;
		long mismatchesBefore = Rust.Mismatches;
		long[] branch = new long[5];
		long disagree = 0;
		long total = 0;
		foreach (float p1x in pos) foreach (float p1y in pos) foreach (float d1x in dim) foreach (float d1y in dim)
		foreach (float p2x in pos) foreach (float p2y in pos) foreach (float d2x in dim) foreach (float d2y in dim)
		{
			Microsoft.Xna.Framework.Vector2 position1 = new Microsoft.Xna.Framework.Vector2(p1x, p1y);
			Microsoft.Xna.Framework.Vector2 dimensions1 = new Microsoft.Xna.Framework.Vector2(d1x, d1y);
			Microsoft.Xna.Framework.Vector2 position2 = new Microsoft.Xna.Framework.Vector2(p2x, p2y);
			Microsoft.Xna.Framework.Vector2 dimensions2 = new Microsoft.Xna.Framework.Vector2(d2x, d2y);
			bool result = Terraria.Collision.CheckAABBvAABBCollision(position1, dimensions1, position2, dimensions2);
			int b;
			if (!(p1x < p2x + d2x)) { b = 0; }
			else if (!(p1y < p2y + d2y)) { b = 1; }
			else if (!(p1x + d1x > p2x)) { b = 2; }
			else { b = (p1y + d1y > p2y) ? 4 : 3; }
			branch[b]++;
			if (result != (b == 4)) { disagree++; }
			total++;
		}
		long calls = Rust.AabbCalls - callsBefore;
		long mismatches = Rust.Mismatches - mismatchesBefore;
		if (calls == 0)
		{
			throw new InvalidOperationException("CheckAABBvAABBCollision sweep made no Rust calls; the bridge is not up");
		}
		Console.WriteLine("[ORACLE] Tier0 unit1 sweep: cases=" + total + " calls=" + calls + " mismatches=" + mismatches + " classifier-disagrees=" + disagree);
		Console.WriteLine("[ORACLE] Tier0 unit1 branches: A-false=" + branch[0] + " B-false=" + branch[1] + " C-false=" + branch[2] + " D-false=" + branch[3] + " D-true=" + branch[4]);
	}

	/// Tier 0 unit 5 sweep (plans/09): `Collision.CheckAABBvLineCollision`, lineWidth overload (Collision.cs:276).
	///
	/// Grid: object position and both line endpoints each over {-1, 0, 0.5, 1, 2}; object dimensions over {0, 0.5, 1};
	/// lineWidth over {0, 0.5, 2, 6}; the input collision point over {-3, 0.5, 4}. That is 1,687,500 cases, which include
	/// lineStart == lineEnd (degenerate), zero width, large width, and lines inside, outside and touching the box.
	/// Branch counts are the hits of the C# body (Rust.Hit), so reach is measured on the code the Rust mirrors.
	private static void LineWidthSweep()
	{
		float[] p = { -1f, 0f, 0.5f, 1f, 2f };
		float[] d = { 0f, 0.5f, 1f };
		float[] w = { 0f, 0.5f, 2f, 6f };
		float[] c = { -3f, 0.5f, 4f };
		long callsBefore = Rust.LineWidthCalls;
		long mismatchesBefore = Rust.Mismatches;
		long[] before = new long[40];
		for (int b = 0; b < 40; b++) { before[b] = Rust.HitCount(b); }
		long total = 0;
		foreach (float ox in p) foreach (float oy in p) foreach (float odx in d) foreach (float ody in d)
		foreach (float lsx in p) foreach (float lsy in p) foreach (float lex in p) foreach (float ley in p)
		foreach (float lw in w) foreach (float cp0 in c)
		{
			float cp = cp0;
			Terraria.Collision.CheckAABBvLineCollision(new Microsoft.Xna.Framework.Vector2(ox, oy), new Microsoft.Xna.Framework.Vector2(odx, ody), new Microsoft.Xna.Framework.Vector2(lsx, lsy), new Microsoft.Xna.Framework.Vector2(lex, ley), lw, ref cp);
			total++;
		}
		long calls = Rust.LineWidthCalls - callsBefore;
		long mismatches = Rust.Mismatches - mismatchesBefore;
		if (calls == 0)
		{
			throw new InvalidOperationException("CheckAABBvLineCollision sweep made no Rust calls; the bridge is not up");
		}
		Console.WriteLine("[ORACLE] Tier0 unit5 sweep: cases=" + total + " calls=" + calls + " mismatches=" + mismatches);
		string hits = "";
		for (int b = 1; b < 40; b++) { hits += " B" + b.ToString("00") + "=" + (Rust.HitCount(b) - before[b]); }
		Console.WriteLine("[ORACLE] Tier0 unit5 branch hits:" + hits);
	}

	/// Targeted cases for the exact-zero boundaries of unit 5 (plans/09 M09 and M15): num6 == 0 (test 1, B24) and
	/// num8 == 0 (test 2, B25). Geometry: angle 0, line from (0,0) to (L,0), width 2*num, so the line box spans
	/// y in [-num, num]. The object box has its left edge at x = 0 and spans y in [-num, 2*num]: the left edge passes
	/// through both line-end points (0, num) and (0, -num). Its interior contains num strictly, so the zero at (0, num)
	/// is not a corner of the object, and every object corner has |Y| >= num, so no corner hit can supply the same point.
	/// Twelve cases: num in {1, 2}, L in {1, 2, 3}, object width in {0.5, 1}.
	private static void TargetedBoundarySweep()
	{
		long callsBefore = Rust.LineWidthCalls;
		long mismatchesBefore = Rust.Mismatches;
		long b24 = Rust.HitCount(24);
		long b25 = Rust.HitCount(25);
		long total = 0;
		foreach (float num in new float[] { 1f, 2f })
		foreach (float len in new float[] { 1f, 2f, 3f })
		foreach (float dx in new float[] { 0.5f, 1f })
		{
			float lw = 2f * num;
			float cp = 4f;
			Terraria.Collision.CheckAABBvLineCollision(new Microsoft.Xna.Framework.Vector2(0f, -num), new Microsoft.Xna.Framework.Vector2(dx, 3f * num), new Microsoft.Xna.Framework.Vector2(0f, 0f), new Microsoft.Xna.Framework.Vector2(len, 0f), lw, ref cp);
			total++;
		}
		long calls = Rust.LineWidthCalls - callsBefore;
		long mismatches = Rust.Mismatches - mismatchesBefore;
		Console.WriteLine("[ORACLE] Tier0 unit5 targeted boundary: cases=" + total + " calls=" + calls + " mismatches=" + mismatches + " B24(num6==0)=" + (Rust.HitCount(24) - b24) + " B25(num8==0)=" + (Rust.HitCount(25) - b25));
	}

	/// Tier 0 unit 4 sweep (plans/09): `Collision.CheckAABBvLineCollision2` (Collision.cs:265). Grid: object position and both
	/// line endpoints over {-1, 0, 0.5, 1, 2}; object dimensions over {0, 0.5, 1}: 140,625 cases. The gate outcomes are
	/// counted (B26 gate true, B27 gate false). Reconciliation: each gate-false case calls unit 5 once and unit 5 calls
	/// unit 1 once, so lineWidth delta and aabb delta both equal the gate-false count.
	private static void LineCollision2Sweep()
	{
		float[] p = { -1f, 0f, 0.5f, 1f, 2f };
		float[] d = { 0f, 0.5f, 1f };
		long callsBefore = Rust.LineCollision2Calls;
		long mismatchesBefore = Rust.Mismatches;
		long lineWidthBefore = Rust.LineWidthCalls;
		long aabbBefore = Rust.AabbCalls;
		long gateTrue0 = Rust.HitCount(26);
		long gateFalse0 = Rust.HitCount(27);
		long total = 0;
		foreach (float ox in p) foreach (float oy in p) foreach (float odx in d) foreach (float ody in d)
		foreach (float lsx in p) foreach (float lsy in p) foreach (float lex in p) foreach (float ley in p)
		{
			Terraria.Collision.CheckAABBvLineCollision2(new Microsoft.Xna.Framework.Vector2(ox, oy), new Microsoft.Xna.Framework.Vector2(odx, ody), new Microsoft.Xna.Framework.Vector2(lsx, lsy), new Microsoft.Xna.Framework.Vector2(lex, ley));
			total++;
		}
		long calls = Rust.LineCollision2Calls - callsBefore;
		long mismatches = Rust.Mismatches - mismatchesBefore;
		long gateTrue = Rust.HitCount(26) - gateTrue0;
		long gateFalse = Rust.HitCount(27) - gateFalse0;
		long lineWidthDelta = Rust.LineWidthCalls - lineWidthBefore;
		long aabbDelta = Rust.AabbCalls - aabbBefore;
		if (calls == 0)
		{
			throw new InvalidOperationException("CheckAABBvLineCollision2 sweep made no Rust calls; the bridge is not up");
		}
		Console.WriteLine("[ORACLE] Tier0 unit4 sweep: cases=" + total + " calls=" + calls + " mismatches=" + mismatches + " gateTrue(B26)=" + gateTrue + " gateFalse(B27)=" + gateFalse);
		Console.WriteLine("[ORACLE] Tier0 unit4 reconciliation: lineWidth delta=" + lineWidthDelta + " aabb delta=" + aabbDelta + " expected=" + gateFalse + " reconciles=" + (lineWidthDelta == gateFalse && aabbDelta == gateFalse));
	}

	/// Tier 0 unit 6 sweep (plans/09): `DistFromSeg`, `PointOnLine` and `FindOverlapPoints` (Collision.cs:122, :136, :169).
	/// All three are private, so they are driven by reflection. `Epsilon` is asserted to equal `MathF.E` first.
	/// A C# throw (a segment shorter than Epsilon) is counted separately from the value cases; the Rust status is
	/// compared on each throw by the wrapper.
	private static void UnitSixSweep()
	{
		if (Terraria.Collision.Epsilon != MathF.E)
		{
			throw new InvalidOperationException("Collision.Epsilon is " + Terraria.Collision.Epsilon + ", not MathF.E");
		}
		var bf = BindingFlags.NonPublic | BindingFlags.Static;
		MethodInfo dfs = typeof(Terraria.Collision).GetMethod("DistFromSeg", bf);
		MethodInfo pol = typeof(Terraria.Collision).GetMethod("PointOnLine", bf);
		MethodInfo fop = typeof(Terraria.Collision).GetMethod("FindOverlapPoints", bf);
		if (dfs == null || pol == null || fop == null)
		{
			throw new InvalidOperationException("unit 6 methods not found by reflection");
		}
		long dfsB = Rust.DfsCalls, polB = Rust.PolCalls, fopB = Rust.FopCalls, mmB = Rust.Mismatches;
		long[] before = new long[40];
		for (int b = 0; b < 40; b++) { before[b] = Rust.HitCount(b); }
		float[] vals = { -1f, -0f, 0f, 0.25f, 0.5f, 1f, 1.5f, 2f };
		long fopCases = 0;
		foreach (float a in vals) foreach (float b in vals)
		{
			float[] r = (float[])fop.Invoke(null, new object[] { a, b });
			fopCases++;
		}
		float[] ends = { 0f, 1f, 5f, 10f, -5f, 2.7182817f };
		float[] pts = { -1f, 0f, 0.5f, 5f, 10f, 15f };
		long dfsCases = 0, dfsThrows = 0, polCases = 0, polThrows = 0;
		foreach (float px in pts) foreach (float py in pts)
		foreach (float ax in ends) foreach (float ay in ends)
		foreach (float bx in ends) foreach (float by in ends)
		{
			var p = new Microsoft.Xna.Framework.Vector2(px, py);
			var q0 = new Microsoft.Xna.Framework.Vector2(ax, ay);
			var q1 = new Microsoft.Xna.Framework.Vector2(bx, by);
			float u = 0f;
			try { dfs.Invoke(null, new object[] { p, q0, q1, 0.0, u }); } catch (TargetInvocationException) { dfsThrows++; }
			dfsCases++;
			try { pol.Invoke(null, new object[] { p, q0, q1 }); } catch (TargetInvocationException) { polThrows++; }
			polCases++;
		}
		var eps = MathF.E;
		float[] eb = { eps, -eps, BitConverter.Int32BitsToSingle(BitConverter.SingleToInt32Bits(eps) - 1), BitConverter.Int32BitsToSingle(BitConverter.SingleToInt32Bits(eps) + 1) };
		foreach (float d in eb)
		{
			var p = new Microsoft.Xna.Framework.Vector2(5f, d);
			var q0 = new Microsoft.Xna.Framework.Vector2(0f, 0f);
			var q1 = new Microsoft.Xna.Framework.Vector2(10f, 0f);
			float u = 0f;
			try { dfs.Invoke(null, new object[] { p, q0, q1, 0.0, u }); } catch (TargetInvocationException) { dfsThrows++; }
			dfsCases++;
			try { pol.Invoke(null, new object[] { p, q0, q1 }); } catch (TargetInvocationException) { polThrows++; }
			polCases++;
		}
		long dfsCalls = Rust.DfsCalls - dfsB, polCalls = Rust.PolCalls - polB, fopCalls = Rust.FopCalls - fopB, mism = Rust.Mismatches - mmB;
		Console.WriteLine("[ORACLE] Tier0 unit6 sweep: FindOverlapPoints cases=" + fopCases + " calls=" + fopCalls + "; DistFromSeg cases=" + dfsCases + " throws=" + dfsThrows + " calls=" + dfsCalls + "; PointOnLine cases=" + polCases + " throws=" + polThrows + " calls=" + polCalls + "; mismatches=" + mism);
		string hits = "";
		for (int b = 28; b <= 36; b++) { hits += " B" + b + "=" + (Rust.HitCount(b) - before[b]); }
		Console.WriteLine("[ORACLE] Tier0 unit6 branch hits:" + hits);
	}

	/// Pin the generators after the world has settled, so whatever loading consumed is discarded
	/// and tick 0 is the same point in the stream every run. `WorldGen.genRand` is a property alias
	/// for `Main.rand` (WorldGen.cs:4362), so this pins worldgen's stream too.
	private static void PinRandom()
	{
		int seed = Setting("ORACLE_SEED", 12345);
		Main.rand = new UnifiedRandom(seed);
		Main.TileFrameSeed = 987654321uL;
		// Pin the wind counters. `Main.ResetWindCounter` seeds them from
		// `FastRandom.CreateWithRandomSeed()`, which is `new FastRandom(Guid.NewGuid().GetHashCode())`
		// (Utilities/FastRandom.cs:37-40) -- a generator nothing else pins. The counter ticks down
		// every update and, on reaching zero, the wind roll draws from `Main.rand`
		// (Main.cs:60158-60180). A different starting value therefore fires that roll on a
		// different tick, which is one stray draw at a run-specific moment.
		//
		// This was the residual recorded in Step 3/E: across five runs the state hash matched
		// everywhere, while the RNG cursor diverged by exactly one at a tick that moved between
		// batches (518, 534). Fixed values keep the same code running, just at a predictable time,
		// rather than skipping the draws altogether.
		Main.windCounter = 1200;
		Main.extremeWindCounter = 20;
		Console.WriteLine("[ORACLE] rng pinned, seed " + seed + "; wind counters fixed");
	}

	/// `Main.rand`'s stream position, read from UnifiedRandom's private cursor without taking a
	/// number. This is the field that exposed the client's nondeterminism, so it is kept here as
	/// the primary health check: if `rng` ever diverges between two runs, the oracle is lying.
	private static long RngPos()
	{
		if (_inext == null)
		{
			_inext = typeof(UnifiedRandom).GetField("inext", BindingFlags.NonPublic | BindingFlags.Instance);
		}
		if (_inext == null || Main.rand == null)
		{
			return -1L;
		}
		return (long)(uint)_inext.GetValue(Main.rand);
	}


	/// Luck values for the scripted hits, cycled in order: two that always take the luck branch
	/// (the NextFloat draw is below 2 whatever it returns), one of each sign at a fraction that
	/// sometimes does, and zero.
	private static readonly float[] LuckSchedule = { 2f, -2f, 0.5f, -0.5f, 0f };

	private static int _luck = -1;

	/// `ORACLE_LUCK=1` turns the luck schedule on. Off by default, so the default baseline is unchanged.
	private static bool LuckScript()
	{
		if (_luck == -1)
		{
			_luck = (Environment.GetEnvironmentVariable("ORACLE_LUCK") == "1") ? 1 : 0;
		}
		return _luck == 1;
	}


	// ---- Piece 1 of plans/08: item use and aim, behind ORACLE_INPUT=1 ------------------------------
	//
	// Nothing here is ported. It scripts a player's use of the copper pickaxe on one dirt tile, so
	// the tile breaks through the game's own PickTile path. Every input is set from Activity, which
	// runs before UpdatePlayers, and the game's own code reads it. See plans/07 for the seam analysis.

	private const int InputHoldStart = 150;
	private const int InputHoldMax = 400;
	private const long InputUsePeriod = 30L;

	private static int _input = -1;
	private static int _inputTileX, _inputTileY;
	private static bool _inputReady;
	private static bool _inputBroke;
	private static long _inputBrokeTick = -1L;
	private static int _inputRealUses;
	private static int _inputSwingsToBreak = -1;
	private static int _inputPrevAnimation;
	private static long _inputAimMismatch;
	private static long _inputHeldTypeMismatch;
	private static long _inputHeldTicks;
	private static int _inputPickType;
	private static bool _inputHolding;
	private static int _inputDirectSwings;
	private static readonly string[] _pickSamples = new string[8];
	private static int _pickSampleCount;
	private static bool _inputAimOn;
	private static long _inputAimCalls;
	private static long _inputAimWrites;
	private static int _inputLastMouseX, _inputLastMouseY, _inputReadBackX, _inputReadBackY;
	private static int _inputPickPrevType;
	private static readonly string[] _inputSamples = new string[8];
	private static int _inputSampleCount;
	private static int _inputOrigType = -1;

	/// `ORACLE_PICK_DRIVER=0` turns off the direct PickTile call, so the swing alone decides what breaks (plans/10 transform
	/// check). On by default, so every other run is unchanged.
	private static int _pickDriver = -1;

	private static bool PickDriverOn()
	{
		if (_pickDriver == -1)
		{
			_pickDriver = (Environment.GetEnvironmentVariable("ORACLE_PICK_DRIVER") == "0") ? 0 : 1;
		}
		return _pickDriver == 1;
	}

	/// `ORACLE_INPUT=1` turns on scripted item use. Off by default, so the default baseline is unchanged.
	private static bool InputScript()
	{
		if (_input == -1)
		{
			_input = (Environment.GetEnvironmentVariable("ORACLE_INPUT") == "1") ? 1 : 0;
		}
		return _input == 1;
	}

	/// Tick-0 setup. Each assertion throws, so a failed precondition ends the run loudly rather than
	/// reading as a logic failure later.
	private static void InputSetup()
	{
		// The injection design rests on this. ResetControls (Player.cs:29306) clears controlUseItem,
		// and its only call site is gated on i == Main.myPlayer (Player.cs:24959).
		if (Main.myPlayer != 255)
		{
			throw new InvalidOperationException("ORACLE_INPUT: Main.myPlayer is " + Main.myPlayer + ", expected 255; the controlUseItem injection assumes it");
		}
		// Doubles pick damage in a "for the worthy" world (Player.cs:54569), which would change the swing count.
		if (Main.getGoodWorld)
		{
			throw new InvalidOperationException("ORACLE_INPUT: getGoodWorld is set; pick damage would double and the swing count would be wrong");
		}
		Player p = Main.player[SyntheticPlayer.Slot];
		// The named constant, never the literal: CopperPickaxeOld = -13 also exists (ItemID.cs:1520).
		p.inventory[0].SetDefaults(Terraria.ID.ItemID.CopperPickaxe);
		// A server runs the use gate for a non-local player as `flag2 &= lastItemUseAttemptSuccess` (Player.cs:43173).
		// That bit is only written by the remote client's packet (MessageBuffer.cs:1052), so the scripted player
		// stands in for a client whose attempts succeed. Without it every use is refused after TryStartUse.
		p.lastItemUseAttemptSuccess = true;
		p.selectedItemState.Select(0);
		_inputPickType = Terraria.ID.ItemID.CopperPickaxe;

		// Target: the first solid dirt tile in a fixed scan, within the pick's reach of the player
		// (tileRangeX = 5, tileRangeY = 3, Player.cs:2475-2477). The scan order is fixed, so every run picks the same tile.
		int px = (int)((p.position.X + (float)p.width * 0.5f) / 16f);
		int py = (int)((p.position.Y + (float)p.height * 0.5f) / 16f);
		bool found = false;
		for (int dy = 0; dy <= 3 && !found; dy++)
		{
			for (int dx = -3; dx <= 3 && !found; dx++)
			{
				int x = px + dx;
				int y = py + dy;
				Tile t = Main.tile[x, y];
				if (t != null && t.active() && (t.type == 0 || t.type == 2))
				{
					_inputTileX = x;
					_inputOrigType = t.type;
					_inputTileY = y;
					found = true;
				}
			}
		}
		if (!found)
		{
			// Diagnostic, once, on the failure path only: the tile types in the reach window, so the scan can be fixed from data.
			for (int dy = -4; dy <= 4; dy++)
			{
				string row = "ORACLE_INPUT window y=" + (py + dy) + ":";
				for (int dx = -4; dx <= 4; dx++)
				{
					Tile w = Main.tile[px + dx, py + dy];
					row += " " + ((w == null) ? "null" : (w.active() ? w.type.ToString() : "air"));
				}
				Console.WriteLine(row);
			}
			throw new InvalidOperationException("ORACLE_INPUT: no dirt tile within reach of the player (player tile " + px + "," + py + ")");
		}
		// A missed break must not be mistaken for a logic failure: damage is forced to 0 when this fails (Player.cs:54565).
		if (!WorldGen.CanKillTile(_inputTileX, _inputTileY))
		{
			throw new InvalidOperationException("ORACLE_INPUT: CanKillTile(" + _inputTileX + "," + _inputTileY + ") is false");
		}
		_inputReady = true;
		Console.WriteLine("[ORACLE] input: pick " + _inputPickType + " in slot 0, target tile " + _inputTileX + "," + _inputTileY + ", screenPosition " + Main.screenPosition);
	}

	/// Per tick, before UpdatePlayers. Aim is set through the inputs (Main.mouseX/Y), not through
	/// tileTargetX/Y, which Player.Update overwrites (Player.cs:25584-25585). The write is constant for the run.
	private static void InputTick(long t)
	{
		if (!_inputReady)
		{
			return;
		}
		Player p = Main.player[SyntheticPlayer.Slot];

		// Real uses, counted as the start of an animation (0 -> positive), not as presses.
		if (p.itemAnimation > 0 && _inputPrevAnimation == 0)
		{
			_inputRealUses++;
		}
		_inputPrevAnimation = p.itemAnimation;

		// Probes read the previous tick's update. Mismatches are counted, not printed, so no I/O runs here.
		if (_inputHolding)
		{
			_inputHeldTicks++;
			if (_inputSampleCount < _inputSamples.Length)
			{
				_inputSamples[_inputSampleCount++] = "held tick " + t + ": tileTarget=" + Player.tileTargetX + "," + Player.tileTargetY + " mouse=" + Main.mouseX + "," + Main.mouseY + " gravDir=" + p.gravDir + " itemAnimation=" + p.itemAnimation + " controlUseItem=" + p.controlUseItem;
			}
			if (Player.tileTargetX != _inputTileX || Player.tileTargetY != _inputTileY)
			{
				_inputAimMismatch++;
			}
			if (p.HeldItem == null || p.HeldItem.type != _inputPickType)
			{
				_inputHeldTypeMismatch++;
			}
		}

		// Broken means the tile is no longer active. Grass may become dirt when mined, so a type change alone is not a break.
		Tile target = Main.tile[_inputTileX, _inputTileY];
		bool dirt = target != null && target.active();
		if (_inputPickPrevType == 0 && !dirt && !_inputBroke)
		{
			_inputBroke = true;
			_inputBrokeTick = t;
			_inputSwingsToBreak = _inputDirectSwings;
		}
		_inputPickPrevType = dirt ? 0 : 1;

		if (!_inputBroke && t >= InputHoldStart && t < InputHoldStart + InputHoldMax)
		{
			// The aim itself is written by Aim(), after the zoom restore in DoUpdate (csharp/WIRING.md).
			_inputAimOn = true;
			// Pulsed, not held. ItemCheck starts a use only when releaseUseItem is set, and releaseUseItem is
			// driven to !controlUseItem every tick (Player.cs:43246). Holding it true annihilates the edge, so the
			// switch goes off for one tick per InputUsePeriod: that tick sets releaseUseItem, and the next tick's
			// press starts the use (Player.cs:43150). The period must exceed useAnimation (23).
			p.controlUseItem = ((t - InputHoldStart) % InputUsePeriod) != 0L;
			// Direct mining, once per swing period, on the tick after the release edge. Player.PickTile is public and
			// is the arithmetic swing_damage needs (GetPickaxeDamage and the >= 100 threshold, Player.cs:54502-54636).
			// It bypasses ItemCheck_OwnerOnlyCode, which only the owner runs (Player.cs:43756); see LOG.md. Counted here.
			if (PickDriverOn() && ((t - InputHoldStart) % InputUsePeriod) == 1L)
			{
				_inputDirectSwings++;
				Tile tBefore = Main.tile[_inputTileX, _inputTileY];
				string beforeText = "type=" + tBefore.type + " active=" + tBefore.active();
				p.PickTile(_inputTileX, _inputTileY, p.inventory[0].pick);
				Tile tAfter = Main.tile[_inputTileX, _inputTileY];
				if (_pickSampleCount < _pickSamples.Length)
				{
					_pickSamples[_pickSampleCount++] = "call " + _inputDirectSwings + " tick " + t + ": before " + beforeText + " after type=" + tAfter.type + " active=" + tAfter.active();
				}
			}
			_inputHolding = true;
		}
		else
		{
			p.controlUseItem = false;
			_inputHolding = false;
			_inputAimOn = false;
		}
	}

	/// Called from DoUpdate after PlayerInput.SetZoom_Unscaled() (server Main.cs, csharp/WIRING.md). That call
	/// restores Main.mouseX from a cache that is 0 on a headless server, so an aim written earlier in the tick
	/// is wiped before UpdatePlayers. Writing here makes Player.Update compute the target tile itself.
	public static void Aim()
	{
		_inputAimCalls++;
		if (!_inputAimOn || !_inputReady)
		{
			return;
		}
		// Inverted so that floor((mouse + screen)/16) lands on the target tile; the 8-pixel margin absorbs the rounding.
		Player p = Main.player[SyntheticPlayer.Slot];
		Main.mouseX = (int)Math.Round(16.0 * _inputTileX + 8.0 - (double)Main.screenPosition.X);
		if (p.gravDir == -1f)
		{
			Main.mouseY = (int)Math.Round((double)Main.screenPosition.Y + (double)Main.screenHeight - (16.0 * _inputTileY + 8.0));
		}
		else
		{
			Main.mouseY = (int)Math.Round(16.0 * _inputTileY + 8.0 - (double)Main.screenPosition.Y);
		}
		_inputAimWrites++;
		_inputLastMouseX = Main.mouseX;
		_inputLastMouseY = Main.mouseY;
	}

	/// Printed once, at exit, from memory. Each failure mode has its own line, so they stay distinguishable.
	private static void InputReport()
	{
		if (!InputScript() || !_inputReady)
		{
			return;
		}
		for (int i = 0; i < _pickSampleCount; i++)
		{
			Console.WriteLine("[ORACLE] direct mining sample: " + _pickSamples[i]);
		}
		Console.WriteLine("[ORACLE] direct mining: PickTile calls=" + _inputDirectSwings + " pick=" + (_inputReady ? Main.player[SyntheticPlayer.Slot].inventory[0].pick : 0) + " broke=" + _inputBroke + " swings to break=" + _inputSwingsToBreak);
		Console.WriteLine("[ORACLE] input report: target " + _inputTileX + "," + _inputTileY + " tileType=" + (Main.tile[_inputTileX, _inputTileY] == null ? -1 : (int)Main.tile[_inputTileX, _inputTileY].type) + " broke=" + _inputBroke + " breakTick=" + _inputBrokeTick);
		Console.WriteLine("[ORACLE] input report: real uses=" + _inputRealUses + " swings to break=" + _inputSwingsToBreak + " (expect 3 on dirt at 35 per swing)");
		for (int i = 0; i < _inputSampleCount; i++)
		{
			Console.WriteLine("[ORACLE] input sample: " + _inputSamples[i]);
		}
		Console.WriteLine("[ORACLE] input report: Aim calls=" + _inputAimCalls + " aim writes=" + _inputAimWrites + " last mouse=" + _inputLastMouseX + "," + _inputLastMouseY + " read back=" + _inputReadBackX + "," + _inputReadBackY);
		Console.WriteLine("[ORACLE] input report: aim mismatches=" + _inputAimMismatch + " held-type mismatches=" + _inputHeldTypeMismatch + " held ticks=" + _inputHeldTicks);
	}

	private static int _activity = -1;

	/// Scripted server-side activity, so the recorded run actually exercises the code paths a
	/// replacement will touch.
	///
	/// Without it the oracle is reproducible but blind: an empty server leaves 375 of 600 ticks
	/// with no state change at all, and `Main.CalculateDamageNPCsTake` -- the first intended
	/// replacement -- is never called, so replacing it with `return 0;` would pass the gate.
	/// A gate that cannot fail is not a gate.
	///
	/// Everything here is keyed to the tick number and nothing consults wall-clock time, so the
	/// schedule is identical every run. It is enabled whenever ORACLE_HASH is set.
	private static void Activity()
	{
		if (_activity == -1)
		{
			_activity = (Environment.GetEnvironmentVariable("ORACLE_NO_ACTIVITY") == "1") ? 0 : 1;
			if (_activity == 1)
			{
				// Tile edits below must never reach the world file. The run is killed or exits
				// through Environment.Exit, which skips the save path, but autosave would not ask.
				Main.autoSave = false;
			}
		}
		if (_activity == 0)
		{
			return;
		}
		IEntitySource src = new EntitySource_DebugCommand();
		long t = _tick;
		// The scripted player, active from tick 0 (SyntheticPlayer.cs). Before any NPC or tile edit, so
		// the order of setup is fixed.
		if (t == 0L)
		{
			SyntheticPlayer.Activate();
		}
		if (t == 0L && InputScript())
		{
			InputSetup();
		}
		// Populate: a few NPCs of different AI styles, at fixed offsets from spawn.
		if (t == 30L)
		{
			int[] types = new int[6] { 1, 1, 2, 2, 3, 3 };
			for (int i = 0; i < types.Length; i++)
			{
				NPC.NewNPC(src, (Main.spawnTileX + 6 + i * 3) * 16, (Main.spawnTileY - 4) * 16, types[i]);
			}
		}
		// Break a row of tiles below spawn: exercises tile breaking and the item drops it creates.
		if (t >= 60L && t < 76L)
		{
			WorldGen.KillTile(Main.spawnTileX - 8 + (int)(t - 60L), Main.spawnTileY + 3);
		}
		// Water into the hole, so the liquid simulation has something to settle.
		if (t == 90L)
		{
			for (int i = 0; i < 8; i++)
			{
				int x = Main.spawnTileX - 8 + i;
				int y = Main.spawnTileY + 3;
				Tile tl = Main.tile[x, y];
				if (tl != null)
				{
					tl.liquid = byte.MaxValue;
					Liquid.AddWater(x, y);
				}
			}
		}
		// Strike an NPC on a fixed cadence. This is the path through
		// Main.CalculateDamageNPCsTake and NPC knockback -- the first replacement targets -- so
		// the gate is sensitive to them.
		if (t >= 120L && t % 20L == 0L)
		{
			for (int i = 0; i < Main.npc.Length; i++)
			{
				NPC n = Main.npc[i];
				if (n != null && n.active && n.life > 0)
				{
					n.StrikeNPC(12, 3f, 1, (t % 40L == 0L));
					break;
				}
			}
		}
		// Hit the scripted player on a fixed cadence, offset from the NPC strikes. This is the path
		// through Player.Hurt into Main.CalculateDamagePlayersTake (Player.cs:38606), the second
		// replacement, which therefore gets its first in-situ coverage here.
		// Luck configuration: a hit every 20 ticks (24 hits), so every reachable row gets hits within 600 ticks (plans/11).
		// The default configuration keeps its 40-tick cadence, so the default baseline is unchanged.
		long hitPeriod = LuckScript() ? 20L : 40L;
		if (t >= 130L && t % hitPeriod == 10L && SyntheticPlayer.Wanted)
		{
			// Defense is a scripted stat. The game recomputes it from equipment every update (ResetEffects
			// sets it to 0), and this player has none, so the script sets it here, in the same tick and
			// just before the hit. Activity runs before UpdatePlayers, so nothing resets it in between.
			Main.player[SyntheticPlayer.Slot].statDefense = SyntheticPlayer.Defense;
			int hit = 12;
			if (LuckScript())
			{
				// plans/05 item 4: the scripted player carries luck, and the hit's damage is rolled through
				// Main.DamageVar with that luck, so both luck branches run and their result reaches the state.
				// Luck changes the number of rand draws, so this configuration has its own baseline.
				float luck = LuckSchedule[((t - 130L) / hitPeriod) % LuckSchedule.Length];
				Main.player[SyntheticPlayer.Slot].luck = luck;
				hit = LuckedDamageVar(t, luck);
			}
			Main.player[SyntheticPlayer.Slot].Hurt(PlayerDeathReason.LegacyDefault(), hit, 1);
		}
		if (InputScript())
		{
			InputTick(t);
		}
	}

	// ---- plans/11: DamageVar luck branches, behind ORACLE_LUCK=1 -----------------------------------
	//
	// Each scripted luck hit is classified by the branch counter that moved (Main.DamageVar, Main.cs; counters
	// Hit(71..81) are L1..L11 of plans/11). The expected rand draw count of that row is checked against the rng
	// cursor movement across the call. Counting and reading only: no draw, no I/O on the hot path.
	// L1 needs Terraria.Testing.DebugOptions.NoDamageVar, which is set for one scripted hit and restored straight after.
	private const int LuckForceL1Hit = 5;
	private static readonly string[] LuckRowNames = { "L1", "L2", "L3", "L4", "L5", "L6", "L7", "L8", "L9", "L10", "L11" };
	// rand draws per row: L1 0; L2 is the base roll, counted in every row but L1 and not a row of its own.
	private static readonly int[] LuckRowDraws = { 0, 1, 2, 3, 3, 3, 2, 3, 3, 3, 1 };
	// The counters each leaf moves. L1 moves only index 0; L2 (index 1) is on every path except L1.
	private static readonly System.Collections.Generic.Dictionary<int, System.Collections.Generic.HashSet<int>> LuckLeafSets =
		new System.Collections.Generic.Dictionary<int, System.Collections.Generic.HashSet<int>>
		{
			{ 0, new System.Collections.Generic.HashSet<int> { 0 } },
			{ 2, new System.Collections.Generic.HashSet<int> { 1, 2 } },
			{ 4, new System.Collections.Generic.HashSet<int> { 1, 3, 4 } },
			{ 5, new System.Collections.Generic.HashSet<int> { 1, 3, 5 } },
			{ 6, new System.Collections.Generic.HashSet<int> { 1, 6 } },
			{ 8, new System.Collections.Generic.HashSet<int> { 1, 7, 8 } },
			{ 9, new System.Collections.Generic.HashSet<int> { 1, 7, 9 } },
			{ 10, new System.Collections.Generic.HashSet<int> { 1, 10 } },
		};
	private static readonly long[] _luckRowMeasured = new long[11];
	private static long _luckCalls;
	// Hits from the scripted calls only. The counter totals also count the game's own DamageVar calls.
	private static readonly long[] _scriptedHits = new long[11];
	private static long _luckDrawMismatches;
	private static long _luckBranchMismatches;
	private static int _luckHitIndex;
	private static string _luckFirstMismatch = "";

	/// Cursor movement across one call, from UnifiedRandom's inext (values 1..55, so the cycle is 55).
	private static int LuckDrawsBetween(long before, long after)
	{
		return (int)(((after - 1L) - (before - 1L) + 55L) % 55L);
	}

	private static int LuckedDamageVar(long t, float luck)
	{
		int hitIndex = _luckHitIndex++;
		bool forceL1 = hitIndex == LuckForceL1Hit;
		bool savedNoDamageVar = Terraria.Testing.DebugOptions.NoDamageVar;
		if (forceL1)
		{
			Terraria.Testing.DebugOptions.NoDamageVar = true;
		}
		long[] before = new long[11];
		for (int i = 0; i < 11; i++)
		{
			before[i] = Rust.HitCount(71 + i);
		}
		long pos0 = RngPos();
		int hit = Main.DamageVar(12f, luck);
		long pos1 = RngPos();
		Terraria.Testing.DebugOptions.NoDamageVar = savedNoDamageVar;

		// Find the row. Counter index i is Hit(71 + i), named LuckRowNames[i]. The rows form a tree: L2 (the base roll) and
		// L4 / L8 (roll passed) are counted on the way to a leaf, and the leaf decides the draw count. Each leaf moves an
		// exact set of counters, and a call matches only one of them.
		var moved = new System.Collections.Generic.HashSet<int>();
		for (int i = 0; i < 11; i++)
		{
			if (Rust.HitCount(71 + i) != before[i])
			{
				moved.Add(i);
			}
		}
		_luckCalls++;
		foreach (int i in moved)
		{
			_scriptedHits[i]++;
		}
		int row = -1;
		foreach (var kv in LuckLeafSets)
		{
			if (kv.Value.SetEquals(moved))
			{
				row = kv.Key;
				break;
			}
		}
		if (row < 0)
		{
			_luckBranchMismatches++;
			if (_luckFirstMismatch == "")
			{
				_luckFirstMismatch = "branch mismatch hit " + hitIndex + " tick " + t + " moved=" + string.Join(",", moved);
			}
			return hit;
		}
		long draws = LuckDrawsBetween(pos0, pos1);
		_luckRowMeasured[row] = draws;
		if (draws != LuckRowDraws[row])
		{
			_luckDrawMismatches++;
			if (_luckFirstMismatch == "")
			{
				_luckFirstMismatch = "draw mismatch " + LuckRowNames[row] + " hit " + hitIndex + " tick " + t + " expected " + LuckRowDraws[row] + " measured " + draws;
			}
		}
		return hit;
	}

	/// End-of-run luck report: per row, the hit count, the expected and measured draw count, and the mismatch totals.
	private static void LuckReport()
	{
		if (!LuckScript())
		{
			return;
		}
		var rows = new System.Text.StringBuilder();
		for (int r = 0; r < 11; r++)
		{
			// Scripted hits per row, then the counter total over the whole run (the game's own calls included). Leaf rows also show the draw count checked.
			rows.Append(LuckRowNames[r]).Append('=').Append(_scriptedHits[r]).Append(" (all ").Append(Rust.HitCount(71 + r)).Append(')').Append(LuckLeafSets.ContainsKey(r) ? ("[exp " + LuckRowDraws[r] + " got " + _luckRowMeasured[r] + "]") : "").Append(' ');
		}
		Console.WriteLine("[ORACLE] luck report: calls=" + _luckCalls + " draw mismatches=" + _luckDrawMismatches + " branch mismatches=" + _luckBranchMismatches);
		Console.WriteLine("[ORACLE] luck rows: " + rows.ToString().TrimEnd());
		if (_luckFirstMismatch != "")
		{
			Console.WriteLine("[ORACLE] luck first mismatch: " + _luckFirstMismatch);
		}
	}

	private static void Emit()
	{
		ulong h = FnvOffset;
		// Players: a dedicated server may have none connected, so this hashes whoever is active
		// rather than assuming a local player exists.
		int players = 0;
		for (int i = 0; i < Main.player.Length; i++)
		{
			Player pl = Main.player[i];
			if (pl != null && pl.active)
			{
				players++;
				HashI(ref h, i);
				HashF(ref h, pl.position.X);
				HashF(ref h, pl.position.Y);
				HashF(ref h, pl.velocity.X);
				HashF(ref h, pl.velocity.Y);
				HashI(ref h, pl.statLife);
			}
		}
		int npcs = 0;
		for (int i = 0; i < Main.npc.Length; i++)
		{
			NPC n = Main.npc[i];
			if (n != null && n.active)
			{
				npcs++;
				HashI(ref h, i);
				HashI(ref h, n.type);
				HashF(ref h, n.position.X);
				HashF(ref h, n.position.Y);
				HashF(ref h, n.velocity.X);
				HashF(ref h, n.velocity.Y);
				HashI(ref h, n.life);
			}
		}
		int projs = 0;
		for (int i = 0; i < Main.projectile.Length; i++)
		{
			Projectile pr = Main.projectile[i];
			if (pr != null && pr.active)
			{
				projs++;
				HashI(ref h, i);
				HashI(ref h, pr.type);
				HashF(ref h, pr.position.X);
				HashF(ref h, pr.position.Y);
				HashF(ref h, pr.velocity.X);
				HashF(ref h, pr.velocity.Y);
			}
		}
		int items = 0;
		for (int i = 0; i < Main.item.Length; i++)
		{
			WorldItem it = Main.item[i];
			if (it != null && it.active)
			{
				items++;
				HashI(ref h, i);
				HashI(ref h, it.type);
				HashI(ref h, it.stack);
				HashF(ref h, it.position.X);
				HashF(ref h, it.position.Y);
			}
		}
		ulong hEnt = h;
		ulong hTile = FnvOffset;
		for (int y = _rectY; y < _rectY + _rectH; y++)
		{
			for (int x = _rectX; x < _rectX + _rectW; x++)
			{
				if (x < 0 || y < 0 || x >= Main.maxTilesX || y >= Main.maxTilesY)
				{
					HashI(ref h, -1);
					continue;
				}
				// A null entry is "not allocated yet", which is memory management, not game state;
				// hash it as an empty tile. frameX/frameY are left out: they are the visual sprite
				// variant, computed lazily, and were measured to be nondeterministic.
				Tile t = Main.tile[x, y];
				HashI(ref hTile, (t == null) ? 0 : t.type);
				HashI(ref hTile, (t == null) ? 0 : t.wall);
				HashI(ref hTile, (t == null) ? 0 : t.liquid);
				HashI(ref hTile, (t == null) ? 0 : t.sTileHeader);
				HashI(ref h, (t == null) ? 0 : t.type);
				HashI(ref h, (t == null) ? 0 : t.wall);
				HashI(ref h, (t == null) ? 0 : t.liquid);
				HashI(ref h, (t == null) ? 0 : t.sTileHeader);
			}
		}
		_out.WriteLine(string.Format(CultureInfo.InvariantCulture, "ORACLE tick={0} hash=0x{1:x16} he=0x{2:x16} htile=0x{3:x16} guc={4} time={5:R} rng={6} players={7} npcs={8} projs={9} items={10}", _tick, h, hEnt, hTile, Main.GameUpdateCount, Main.time, RngPos(), players, npcs, projs, items));
		if (_tick % 60L == 0L)
		{
			_out.Flush();
		}
	}

	private static void HashI(ref ulong h, long v)
	{
		for (int i = 0; i < 8; i++)
		{
			h = (h ^ (ulong)((v >> (i * 8)) & 0xFF)) * FnvPrime;
		}
	}

	private static void HashF(ref ulong h, float v)
	{
		HashI(ref h, BitConverter.ToInt32(BitConverter.GetBytes(v), 0));
	}

	private static void Close()
	{
		if (_out != null)
		{
			_out.Flush();
			_out.Close();
			_out = null;
		}
	}
}
