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
		if (_limit > 0 && _tick + 1 >= _limit)
		{
			Console.WriteLine("[ORACLE] " + (_tick + 1) + " ticks recorded, exiting");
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
		DamageNPCsTakeSweep();
		DamagePlayersTakeSweep();
		KnockbackSweep();
		DamageVarSweep();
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
		if (t >= 130L && t % 40L == 10L && SyntheticPlayer.Wanted)
		{
			// Defense is a scripted stat. The game recomputes it from equipment every update (ResetEffects
			// sets it to 0), and this player has none, so the script sets it here, in the same tick and
			// just before the hit. Activity runs before UpdatePlayers, so nothing resets it in between.
			Main.player[SyntheticPlayer.Slot].statDefense = SyntheticPlayer.Defense;
			Main.player[SyntheticPlayer.Slot].Hurt(PlayerDeathReason.LegacyDefault(), 12, 1);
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
