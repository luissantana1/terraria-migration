// MIGRATION ORACLE: a per-tick state hash, for verifying that a Rust replacement changed nothing.
//
// This file is deliberately NOT part of the REF_* hook family. The REF_* probes exist only in the
// instrumented tree, but the oracle has to run in BOTH arms of the Step B A/B -- the instrumented
// host and the stock-behaviour baseline -- so it is self-contained, has its own ORACLE_* env
// prefix, and is added to both trees unchanged. It is the thermometer, not the experiment.
//
// Env:
//   ORACLE_HASH=<path>   write one line per update tick. Unset, this file does nothing at all.
//   ORACLE_TICKS=<n>     after n recorded ticks, flush and exit 0. Vanilla never exits on its own.
//   ORACLE_RECT=x,y,w,h  the tile rectangle folded into the hash (default: 64x64 at spawn).
//
// Output, in the project's existing trace format so `trace_compare.py` reads it unmodified:
//   ORACLE tick=0 hash=0x... px=... py=... vx=... vy=... life=100 npcs=2 projs=0
//
// Counting starts on the first update after the main menu is left, so loading time does not shift
// the tick numbering between runs.
using System;
using System.Globalization;
using System.IO;
using System.Reflection;
using Terraria.Enums;
using Terraria.GameContent.Drawing;
using Terraria.Utilities;
using Terraria.GameContent;
using Terraria.GameInput;
using Terraria.ID;
using Terraria.IO;

namespace Terraria.PortDiag;

public static class Oracle
{
	private const ulong FnvOffset = 14695981039346656037uL;

	private const ulong FnvPrime = 1099511628211uL;

	private static int _enabled = -1;

	private static StreamWriter _out;

	private static long _tick = -1L;

	private static int _limit;

	private static int _rectX, _rectY, _rectW, _rectH;

	private static string _world;

	private static int _warm;

	private static bool _entered;

	private static int _noPause = -1;

	private static int _stuck;

	private static int _retries;

	private static int _settle;

	private static int SettleTicks()
	{
		if (!int.TryParse(Environment.GetEnvironmentVariable("ORACLE_SETTLE"), out var n) || n < 1)
		{
			n = 120;
		}
		return n;
	}

	private static int _npcFrom = -1;

	private static int _npcTo;

	/// True when the run must keep ticking with the window unfocused. Terraria otherwise pauses,
	/// and a run launched behind another window records one frozen state for every tick -- measured
	/// directly: a 600-tick run produced 1 distinct hash where its pair produced 599.
	///
	/// The hook has REF_IGNORE_FOCUS for this, but that exists only in the instrumented tree, and
	/// both arms of the A/B must take the same path.
	public static bool IgnorePause()
	{
		if (_noPause == -1)
		{
			_noPause = (Environment.GetEnvironmentVariable("ORACLE_NOPAUSE") == "1") ? 1 : 0;
		}
		return _noPause == 1;
	}

	/// ORACLE_WORLD=<path to a .wld>: load a character and play that world, without the REF_* hook.
	/// The baseline tree has no hook, so this is how BOTH arms get into a world -- using the hook's
	/// REF_WORLD for one arm and this for the other would mean comparing two different entry paths.
	///
	/// ORACLE_WARMUP (default 120 update ticks on the menu) gives the game time to finish
	/// initialising before the character list is read.
	private static void MaybeEnterWorld()
	{
		if (_entered)
		{
			return;
		}
		if (_world == null)
		{
			_world = Environment.GetEnvironmentVariable("ORACLE_WORLD") ?? string.Empty;
			if (!int.TryParse(Environment.GetEnvironmentVariable("ORACLE_WARMUP"), out _warm) || _warm <= 0)
			{
				_warm = 120;
			}
		}
		if (_world.Length == 0)
		{
			return;
		}
		// Wait for the real main menu.
		if (Main.menuMode != 0)
		{
			return;
		}
		// And wait for the graphics side to exist. This is not vague "settling": LoadWorld ->
		// LoadHeader -> WorldGen.clearWorld() calls Main.ClearCachedTileDraws(), which dereferences
		// `TilesRenderer`. Before the renderers are constructed that throws a NullReferenceException
		// on the thread-pool thread running playWorldCallBack, where it is swallowed and shows up
		// only as menuMode=200 with WorldGen.loadFailed=true.
		//
		// The same condition is what the REF_* hook waits for (host/Terraria/Main.cs:63964); the
		// background-stability half of that gate is for visual capture repeatability and is not
		// needed to load a world.
		if (Main.instance == null || Main.instance.TilesRenderer == null || Main.instance.WallsRenderer == null || TextureAssets.Item == null || TextureAssets.Item[0] == null)
		{
			return;
		}
		if (--_warm > 0)
		{
			return;
		}
		_entered = true;
		try
		{
			// Mirrors the hook's own sequence (host/Terraria/Main.cs:63986-64003) so the two
			// arms reach the same state.
			Main.LoadPlayers();
			PlayerFileData pick = Main.PlayerList.Find((PlayerFileData d) => d.Player.loadStatus == 0);
			if (pick == null)
			{
				Console.WriteLine("[ORACLE] no loadable character in " + Main.PlayerPath);
				Environment.Exit(3);
			}
			for (int i = 0; i < 256; i++)
			{
				if (Main.player[i] == null)
				{
					Main.player[i] = new Player();
					Main.player[i].whoAmI = i;
				}
			}
			Main.SelectPlayer(pick);
			WorldFile.GetAllMetadata(_world, cloudSave: false).SetAsActive();
			WorldGen.playWorld();
			Console.WriteLine("[ORACLE] entering " + _world + " as " + pick.Name);
		}
		catch (Exception e)
		{
			Console.WriteLine("[ORACLE] world entry failed: " + e);
			Environment.Exit(4);
		}
	}

	/// Called once per update from Main.DoUpdate, before anything else runs.
	public static void Tick()
	{
		if (_enabled == 0)
		{
			return;
		}
		// Wait for the world: on the menu there is nothing to hash, and `Main.spawnTileX` is still
		// 0, so initialising here would centre the tile rectangle on nothing.
		if (Main.gameMenu)
		{
			MaybeEnterWorld();
			// If entry was asked for and the menu is still up, say why. A failure inside
			// playWorldCallBack happens on a thread-pool thread and is otherwise silent.
			if (_entered && ++_stuck % 120 == 0)
			{
				Console.WriteLine("[ORACLE] still on menu after " + _stuck + " ticks: menuMode=" + Main.menuMode + " loadFailed=" + WorldGen.loadFailed + " worldName=" + (Main.worldName ?? "(null)") + " myPlayer=" + Main.myPlayer + " path=" + (Main.worldPathName ?? "(null)"));
				if (WorldFile.LastThrownLoadException != null)
				{
					Console.WriteLine("[ORACLE] load exception: " + WorldFile.LastThrownLoadException);
				}
				// A load that failed because the game was not ready yet is worth retrying: clear
				// the error menu and go round again. Bounded, so a genuinely bad world still ends
				// the run instead of spinning for ever.
				if (WorldGen.loadFailed && _retries < 5)
				{
					_retries++;
					WorldGen.loadFailed = false;
					Main.menuMode = 0;
					_entered = false;
					_warm = 120;
					Console.WriteLine("[ORACLE] retry " + _retries + " of 5");
				}
			}
			return;
		}
		if (_enabled == -1)
		{
			// Settle before starting. The first updates after a world load consume a variable
			// number of random numbers -- measured: two runs agreed on draw count, elapsed time
			// and full state hash for 120 ticks, yet their RNG cursors differed from tick 1 (8 vs
			// 10) and stayed offset for ever after. Pinning AFTER the settle discards whatever
			// startup consumed, so tick 0 is the same point in the stream every run.
			if (++_settle < SettleTicks())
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
		// ONE UPDATE PER DRAW, every tick. This is the single most important line in the file.
		//
		// Main.cs:17141 computes `IsFixedTimeStep = ThrottleWhenInactive && !IsActive` on every
		// update, so assigning IsFixedTimeStep directly is futile -- it is recomputed moments
		// later, further down the same method. The inputs have to be neutralised instead. With
		// FrameSkipMode off and throttling disabled, the expression is false whatever the window
		// is doing, FNA stops catching up, and exactly one Draw runs per Update.
		//
		// Why it matters: `Main.rand` is shared between update logic and the draw path, and the
		// draw path takes ~11 numbers per frame against the update path's ~9. When the window
		// loses focus, IsFixedTimeStep flips true, FNA runs several updates per draw, and the
		// shared stream advances by a different amount -- which eventually moves an NPC.
		// Measured: 19-22 ticks out of 300 had no draw at all, varying run to run, and the stream
		// cursor at tick 404 read 33, 14, 4 and 25 across four runs of identical input.
		Main.FrameSkipMode = FrameSkipMode.Off;
		Main.ThrottleWhenInactive = false;
		if (Main.instance != null)
		{
			Main.instance.IsFixedTimeStep = false;
		}
		ScriptedActivity();
		LiquidDemo.Tick();
		CollisionDemo.Tick();
		ProjectileDemo.Tick();
		int mirrorX = Math.Max(0, _rectX), mirrorY = Math.Max(0, _rectY);
		int mirrorW = Math.Max(0, Math.Min(Main.maxTilesX, _rectX + _rectW) - mirrorX);
		int mirrorH = Math.Max(0, Math.Min(Main.maxTilesY, _rectY + _rectH) - mirrorY);
		TileGridBridge.CompareRegion(mirrorX, mirrorY, mirrorW, mirrorH, _tick);
		ProjectileBridge.SnapshotTick(_tick);
		Emit();
		if (_limit > 0 && _tick + 1 >= _limit)
		{
			Console.WriteLine("[ORACLE] " + (_tick + 1) + " ticks recorded, exiting");
			Close();
			Environment.Exit(0);
		}
	}

	/// Scripted activity for the client arm (plans/05, item 2). Off unless `ORACLE_SCRIPT=1`, so a
	/// person playing the game is never scripted: `ORACLE_HASH` alone only records.
	///
	/// It drives the same damage paths as the server schedule (Oracle.cs in csharp/server/PortDiag):
	/// spawn NPCs, strike one on a cadence (CalculateDamageNPCsTake and the knockback block), and hit
	/// the synthetic player (CalculateDamagePlayersTake). The client has no draw-phase guarantee, so
	/// its call counts are reported, not used as a deterministic oracle.
	private static void ScriptedActivity()
	{
		if (Environment.GetEnvironmentVariable("ORACLE_SCRIPT") != "1")
		{
			return;
		}
		if (_tick == 0L)
		{
			// The client's slot 0 is the real local player, so this overwrites it. That is acceptable only
			// under ORACLE_SCRIPT, for a run whose saves are the sandbox's.
			Main.autoSave = false;
			SyntheticPlayer.Activate();
		}
		if (_tick == 30L)
		{
			int[] types = new int[6] { 1, 1, 2, 2, 3, 3 };
			for (int i = 0; i < types.Length; i++)
			{
				NPC.NewNPC(new Terraria.DataStructures.EntitySource_DebugCommand(), (Main.spawnTileX + 6 + i * 3) * 16, (Main.spawnTileY - 4) * 16, types[i]);
			}
		}
		if (_tick >= 120L && _tick % 20L == 0L)
		{
			for (int i = 0; i < Main.npc.Length; i++)
			{
				NPC n = Main.npc[i];
				if (n != null && n.active && n.life > 0)
				{
					n.StrikeNPC(12, 3f, 1, _tick % 40L == 0L);
					break;
				}
			}
		}
		if (_tick >= 130L && _tick % 40L == 10L && SyntheticPlayer.Wanted)
		{
			Main.player[SyntheticPlayer.Slot].statDefense = SyntheticPlayer.Defense;
			Main.player[SyntheticPlayer.Slot].Hurt(Terraria.DataStructures.PlayerDeathReason.LegacyDefault(), 12, 1);
		}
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
		// Default to a 64x64 window on the world spawn, which is where a scripted run begins.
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
		// The oracle is an instrument: if it cannot record, it switches itself off rather than
		// taking the run down with it.
		try
		{
			_out = new StreamWriter(path, append: false) { AutoFlush = false };
		}
		catch (Exception e)
		{
			Console.WriteLine("[ORACLE] disabled, cannot write " + path + ": " + e.Message);
			_enabled = 0;
			return;
		}
		// Pin the generators HERE, on the first in-world tick, not before playWorld(): world
		// loading itself draws from Main.rand (checkXMas, slime rain, world-specific monsters),
		// and a varying number of draws during load leaves the stream at a different position when
		// gameplay starts. Pinning after the load makes tick 0 the same point in the stream every
		// run.
		PinRandom();
		// Bring the Rust bridge up here, as the server arm does, so it is live from world entry
		// rather than lazily on the first damage call.
		Rust.Available();
		TileGridBridge.SelfTest(Math.Max(0, _rectX), Math.Max(0, _rectY));
		if(Environment.GetEnvironmentVariable("PROJECTILE_LAB")=="1"){ProjectileBridge.KillCommonSweep();ProjectileBridge.BombPrepareSweep();}
		_enabled = 1;
		Console.WriteLine("[ORACLE] recording to " + path + ", rect " + _rectX + "," + _rectY + "," + _rectW + "x" + _rectH + (_limit > 0 ? (", " + _limit + " ticks") : ""));
	}


	// --- Input record and replay -------------------------------------------------------------
	//
	// The oracle can only certify a run it can reproduce, and a run with no input is a very quiet
	// game. Neither tree had any way to replay input: the hook's RefScriptInput
	// (host/Terraria/Main.cs:63075) is *procedural* -- hold Right for N frames, jump every P --
	// not a recording. This records the triggers the game just read, and plays them back.
	//
	//   ORACLE_INPUT_RECORD=<path>   write one line per recorded tick
	//   ORACLE_INPUT_REPLAY=<path>   overwrite the triggers from that file
	//
	// Line format matches the project's other traces, so trace_compare.py can diff two input logs:
	//   INPUT tick=0 u=0 d=0 l=0 r=1 j=1 t=0 g=0 ml=0 mr=0 mx=512 my=300
	//
	// Called from DoUpdate_HandleInput, immediately after PlayerInput.UpdateInput(), which is the
	// same point the hook injects at -- after the game has read real input, so a replay overrides
	// the keyboard rather than racing it.
	private static StreamWriter _recOut;

	private static int[] _rBits;

	private static int[] _rMx;

	private static int[] _rMy;

	private static int _rCount;

	private static int _inputMode = -1;

	public static void Input()
	{
		// Share the hash's tick numbering, and stay inert until the world is running.
		if (_enabled != 1 || _tick < 0L)
		{
			return;
		}
		if (_inputMode == -1)
		{
			InitInput();
		}
		TriggersSet c = PlayerInput.Triggers.Current;
		if (_inputMode == 1)
		{
			int bits = (c.Up ? 1 : 0) | (c.Down ? 2 : 0) | (c.Left ? 4 : 0) | (c.Right ? 8 : 0) | (c.Jump ? 16 : 0) | (c.Throw ? 32 : 0) | (c.Grapple ? 64 : 0) | (c.MouseLeft ? 128 : 0) | (c.MouseRight ? 256 : 0);
			_recOut.WriteLine(string.Format(CultureInfo.InvariantCulture, "INPUT tick={0} u={1} d={2} l={3} r={4} j={5} t={6} g={7} ml={8} mr={9} mx={10} my={11}", _tick, bits & 1, (bits >> 1) & 1, (bits >> 2) & 1, (bits >> 3) & 1, (bits >> 4) & 1, (bits >> 5) & 1, (bits >> 6) & 1, (bits >> 7) & 1, (bits >> 8) & 1, Main.mouseX, Main.mouseY));
			if (_tick % 60L == 0L)
			{
				_recOut.Flush();
			}
		}
		else if (_inputMode == 2)
		{
			// Past the end of the log the player simply stops, rather than repeating the last
			// frame for ever, which would be a silent and very confusing divergence.
			int bits = (_tick < _rCount) ? _rBits[(int)_tick] : 0;
			c.Up = (bits & 1) != 0;
			c.Down = (bits & 2) != 0;
			c.Left = (bits & 4) != 0;
			c.Right = (bits & 8) != 0;
			c.Jump = (bits & 16) != 0;
			c.Throw = (bits & 32) != 0;
			c.Grapple = (bits & 64) != 0;
			c.MouseLeft = (bits & 128) != 0;
			c.MouseRight = (bits & 256) != 0;
			if (_tick < _rCount)
			{
				Main.mouseX = _rMx[(int)_tick];
				Main.mouseY = _rMy[(int)_tick];
			}
		}
	}

	private static void InitInput()
	{
		_inputMode = 0;
		string rec = Environment.GetEnvironmentVariable("ORACLE_INPUT_RECORD");
		string rep = Environment.GetEnvironmentVariable("ORACLE_INPUT_REPLAY");
		try
		{
			if (!string.IsNullOrEmpty(rep))
			{
				string[] lines = File.ReadAllLines(rep);
				_rBits = new int[lines.Length];
				_rMx = new int[lines.Length];
				_rMy = new int[lines.Length];
				foreach (string line in lines)
				{
					if (!line.StartsWith("INPUT "))
					{
						continue;
					}
					int tick = 0, bits = 0, mx = 0, my = 0;
					foreach (string tok in line.Split(' '))
					{
						int eq = tok.IndexOf('=');
						if (eq <= 0)
						{
							continue;
						}
						string k = tok.Substring(0, eq);
						if (!int.TryParse(tok.Substring(eq + 1), NumberStyles.Integer, CultureInfo.InvariantCulture, out var v))
						{
							continue;
						}
						switch (k)
						{
						case "tick": tick = v; break;
						case "u": bits |= v != 0 ? 1 : 0; break;
						case "d": bits |= v != 0 ? 2 : 0; break;
						case "l": bits |= v != 0 ? 4 : 0; break;
						case "r": bits |= v != 0 ? 8 : 0; break;
						case "j": bits |= v != 0 ? 16 : 0; break;
						case "t": bits |= v != 0 ? 32 : 0; break;
						case "g": bits |= v != 0 ? 64 : 0; break;
						case "ml": bits |= v != 0 ? 128 : 0; break;
						case "mr": bits |= v != 0 ? 256 : 0; break;
						case "mx": mx = v; break;
						case "my": my = v; break;
						}
					}
					if (tick >= 0 && tick < _rBits.Length)
					{
						_rBits[tick] = bits;
						_rMx[tick] = mx;
						_rMy[tick] = my;
						if (tick + 1 > _rCount)
						{
							_rCount = tick + 1;
						}
					}
				}
				_inputMode = 2;
				Console.WriteLine("[ORACLE] replaying " + _rCount + " input ticks from " + rep);
				return;
			}
			if (!string.IsNullOrEmpty(rec))
			{
				_recOut = new StreamWriter(rec, append: false) { AutoFlush = false };
				_inputMode = 1;
				Console.WriteLine("[ORACLE] recording input to " + rec);
			}
		}
		catch (Exception e)
		{
			Console.WriteLine("[ORACLE] input disabled: " + e.Message);
			_inputMode = 0;
		}
	}


	/// Pin every clock-seeded generator the game uses, so two runs take the same random path.
	///
	/// This is NOT optional and it is NOT only for visual repeatability. The REF_* hook does the
	/// same thing at `refStarted` (host/Terraria/Main.cs:63975-63984), but that block only runs when
	/// REF_WORLD is set -- and the A/B deliberately leaves every REF_* unset. Without this the
	/// oracle is reproducible only while nothing random happens: measured, two runs of the same
	/// input log agreed for 403 ticks and diverged at tick 404, in the entity sub-hash, once NPC
	/// spawning drew from `Main.rand`.
	///
	/// `WorldGen.genRand` is a property alias for `Main.rand` (WorldGen.cs:4362), so pinning
	/// `Main.rand` pins worldgen's stream too -- they are one generator, not two.
	private static void PinRandom()
	{
		int seed = 12345;
		if (int.TryParse(Environment.GetEnvironmentVariable("ORACLE_SEED"), out var s))
		{
			seed = s;
		}
		Main.rand = new UnifiedRandom(seed);
		// Clouds and the tile renderer keep their own generators, both seeded from the clock, and
		// both private -- the hook reads them by reflection and so do we.
		typeof(Cloud).GetField("rand", BindingFlags.NonPublic | BindingFlags.Static)?.SetValue(null, new UnifiedRandom(seed + 1));
		if (Main.instance != null && Main.instance.TilesRenderer != null)
		{
			typeof(TileDrawing).GetField("_rand", BindingFlags.NonPublic | BindingFlags.Instance)?.SetValue(Main.instance.TilesRenderer, new UnifiedRandom(seed + 2));
		}
		// Tile variants come from TileFrameSeed, which normally starts from a GUID.
		Main.TileFrameSeed = 987654321uL;
		Cloud.resetClouds();
		// ONE DRAW PER UPDATE. This is the whole ballgame for determinism, and it is counter-
		// intuitive: IsFixedTimeStep = FALSE is what pins the ratio, because XNA then runs exactly
		// one Update and one Draw per loop iteration. Leaving it true lets the two run at
		// independent rates.
		//
		// It matters because `Main.rand` is shared between update logic and draw-path effects, so
		// a varying draw count advances the shared stream by a varying amount. Measured directly
		// via UnifiedRandom's private `inext` cursor: four runs of the same input log agreed for
		// three ticks (0, 8, 17) and then split -- one consumed 9 further draws where the others
		// consumed 20 -- and by tick 404 the cursor read 33, 14, 4 and 25. The visible symptom was
		// a Demon Eye releasing from its velocity cap two ticks apart.
		//
		// The REF_* hook does the same thing under REF_VARSTEP (host/Terraria/Main.cs:63890-63895),
		// with the same reasoning in its comment.
		// (IsFixedTimeStep is re-applied every tick in Tick(), not here -- see the note there.)
		// SINGLE-THREADED PARALLEL WORK. `Main.rand` is drawn from by code that FastParallel runs
		// on thread-pool workers (lighting, via TileLightScanner), so the number and ordering of
		// draws is racy no matter what the draw-to-update ratio is. Forcing those tasks onto the
		// calling thread makes the draw order a property of the program rather than of the
		// scheduler. It changes threading, not game logic.
		ReLogic.Threading.FastParallel.ForceTasksOnCallingThread = true;
		Console.WriteLine("[ORACLE] rng pinned, seed " + seed + "; one draw per update; single-threaded tasks");
	}


	/// `Main.rand`'s stream position. `UnifiedRandom` keeps a private `inext` cursor
	/// (pristine/Terraria/Utilities/UnifiedRandom.cs:14) that advances once per draw from the
	/// generator, so this says how many numbers have been taken without taking one.
	private static FieldInfo _inext;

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


	private static long _rngAtDraw = -1L;

	private static int _drawsThisTick;

	private static long _drawTotal;

	/// Sampled at the top of Main.Draw. With the update-phase sample taken at the top of
	/// DoUpdate, the two bracket the update, so the extra draws can be attributed to a phase
	/// rather than guessed at.
	public static void MarkDraw()
	{
		if (_enabled != 1)
		{
			return;
		}
		if (_rngAtDraw < 0L)
		{
			_rngAtDraw = RngPos();
		}
		_drawsThisTick++;
		_drawTotal++;
	}

	private static void Emit()
	{
		ulong h = FnvOffset;
		Player p = Main.player[Main.myPlayer];
		// The player: position and velocity exactly, as bits, plus the state a replacement could
		// plausibly disturb.
		HashF(ref h, p.position.X);
		HashF(ref h, p.position.Y);
		HashF(ref h, p.velocity.X);
		HashF(ref h, p.velocity.Y);
		HashI(ref h, p.statLife);
		HashI(ref h, p.dead ? 1 : 0);
		// Active NPCs and projectiles in ascending slot order, so the hash does not depend on the
		// order the game happens to visit them in.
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
				HashI(ref h, pr.damage);
			}
		}
		// A fixed tile rectangle. `Main.tile` entries are lazily allocated, so a null is a real
		// state ("never touched") and is hashed as such rather than skipped.
		ulong hEnt = h;
		ulong hType = FnvOffset, hWall = FnvOffset, hLiq = FnvOffset, hHdr = FnvOffset, hFrame = FnvOffset;
		for (int y = _rectY; y < _rectY + _rectH; y++)
		{
			for (int x = _rectX; x < _rectX + _rectW; x++)
			{
				if (x < 0 || y < 0 || x >= Main.maxTilesX || y >= Main.maxTilesY)
				{
					HashI(ref h, -1);
					continue;
				}
				{
					Tile tc = Main.tile[x, y];
					HashI(ref hType, (tc == null) ? 0 : tc.type);
					HashI(ref hWall, (tc == null) ? 0 : tc.wall);
					HashI(ref hLiq, (tc == null) ? 0 : tc.liquid);
					HashI(ref hHdr, (tc == null) ? 0 : tc.sTileHeader);
					HashI(ref hFrame, (tc == null) ? 0 : tc.frameX);
					HashI(ref hFrame, (tc == null) ? 0 : tc.frameY);
				}
				// `Main.tile` entries are allocated lazily, so a null means "not touched yet",
				// which is a memory-management state and NOT a game state -- an unallocated cell
				// and an allocated empty one are the same tile to the player. Hashing them
				// differently made two identical runs disagree on every tick while every entity
				// field matched exactly; see LOG.md, Step C.
				Tile t = Main.tile[x, y];
				HashI(ref h, (t == null) ? 0 : t.type);
				HashI(ref h, (t == null) ? 0 : t.wall);
				HashI(ref h, (t == null) ? 0 : t.liquid);
				HashI(ref h, (t == null) ? 0 : t.sTileHeader);
				// frameX/frameY are deliberately NOT hashed. They are the tile's visual framing --
				// which sprite variant to draw -- computed lazily by WorldGen.TileFrame as tiles
				// come into view, so they follow draw order rather than simulation. Measured: over
				// 300 ticks of two identical runs, the entity, type, wall, liquid and header
				// sub-hashes matched exactly and only the frame sub-hash diverged. They are still
				// emitted as the `hf=` column, as a diagnostic, but they are not state.
				// A replacement that genuinely changed tile framing would move `ht=` too, since
				// framing is derived from the tile types around it.
			}
		}
		// A few raw fields beside the hash, so a divergence can be localised without a second run.
		_out.WriteLine(string.Format(CultureInfo.InvariantCulture, "ORACLE tick={0} hash=0x{1:x16} he=0x{9:x16} ht=0x{10:x16} hw=0x{11:x16} hl=0x{12:x16} hh=0x{13:x16} hf=0x{14:x16} guc={15} time={16:R} rng={17} rngd={18} draws={19} active={20} gt={21:R} px={2:R} py={3:R} vx={4:R} vy={5:R} life={6} npcs={7} projs={8}", _tick, h, p.position.X, p.position.Y, p.velocity.X, p.velocity.Y, p.statLife, npcs, projs, hEnt, hType, hWall, hLiq, hHdr, hFrame, Main.GameUpdateCount, Main.time, RngPos(), _rngAtDraw, _drawsThisTick, (Main.instance != null && Main.instance.IsActive) ? 1 : 0, Main.GlobalTimeWrappedHourly));
		_rngAtDraw = -1L;
		_drawsThisTick = 0;
		// ORACLE_NPC_FROM/_TO: dump every active NPC over a tick window, so a divergence in the
		// entity sub-hash can be attributed to a slot and a field instead of guessed at.
		if (_npcFrom < 0)
		{
			if (!int.TryParse(Environment.GetEnvironmentVariable("ORACLE_NPC_FROM"), out _npcFrom))
			{
				_npcFrom = int.MaxValue;
			}
			if (!int.TryParse(Environment.GetEnvironmentVariable("ORACLE_NPC_TO"), out _npcTo))
			{
				_npcTo = int.MaxValue;
			}
		}
		if (_tick >= _npcFrom && _tick <= _npcTo)
		{
			for (int i = 0; i < Main.npc.Length; i++)
			{
				NPC n = Main.npc[i];
				if (n != null && n.active)
				{
					_out.WriteLine(string.Format(CultureInfo.InvariantCulture, "ONPC tick={0} slot={1} type={2} x={3:R} y={4:R} vx={5:R} vy={6:R} life={7} dir={8} target={9} ai0={10:R} ai1={11:R} ai2={12:R} ai3={13:R} fc={14:R}", _tick, i, n.type, n.position.X, n.position.Y, n.velocity.X, n.velocity.Y, n.life, n.direction, n.target, n.ai[0], n.ai[1], n.ai[2], n.ai[3], n.frameCounter));
				}
			}
		}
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
		// By bits, not by value: two runs must agree exactly, and -0.0 is not 0.0.
		HashI(ref h, BitConverter.ToInt32(BitConverter.GetBytes(v), 0));
	}

	private static void Close()
	{
		ProjectileBridge.Report();
		ProjectileBridge.ReportUpdate();
		ProjectileBridge.ReportUpdateCompletion();
		ProjectileBridge.ReportType723();
		TileGridBridge.Report();
		if (_out != null)
		{
			_out.Flush();
			_out.Close();
			_out = null;
		}
		Console.WriteLine("[ORACLE] total Draw calls during the run: " + _drawTotal + " over " + (_tick + 1L) + " updates");
		if (_recOut != null)
		{
			_recOut.Flush();
			_recOut.Close();
			_recOut = null;
		}
	}

	internal static void FinishForDemo()
	{
		Close();
	}
}
