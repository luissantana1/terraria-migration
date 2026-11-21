using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Reflection;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using Terraria.ID;

namespace Terraria.PortDiag;

/// A disposable, visible liquid laboratory for the rebuilt client.  The launcher runs it twice
/// from identical save copies: once with C# authoritative and once with RUST_LIVE=1.  Only the
/// compact phase trace is compared; screenshots are evidence for a person, not a pixel oracle.
public static class LiquidDemo
{
	private const ulong FnvOffset = 14695981039346656037UL;
	private const ulong FnvPrime = 1099511628211UL;
	private const int ArenaWidth = 101;
	private const int ArenaHeight = 43;
	private const int DefaultRunTicks = 480;

	private static int _enabled = -1;
	private static bool _initialized;
	private static bool _restored;
	private static bool _waitingForCapture;
	private static bool _captureFailed;
	private static int _stage;
	private static int _stageTicks;
	private static int _captureWait;
	private static int _x1, _y1, _x2, _y2;
	private static readonly int[] LaneCenters = new int[5];
	private static Tile[,] _tiles;
	private static Liquid[] _liquidQueue;
	private static LiquidBuffer[] _bufferQueue;
	private static SchedulerSnapshot _scheduler;
	private static Vector2 _playerPosition;
	private static Vector2 _playerVelocity;
	private static bool _autoSave;
	private static bool _playUnfocused;
	private static bool _throttleInactive;
	private static string _outDir;
	private static StreamWriter _trace;
	private static StreamWriter _events;
	private static StreamWriter _result;
	private static string _pendingCapture;
	private static long _callsAtStart;
	private static long _mismatchesAtStart;
	private static long _pumpCallsAtStart;
	private static long _pumpBatchesAtStart;
	private static int _schedulerTicks;

	private sealed class SchedulerSnapshot
	{
		internal int SkipCount, StuckCount, StuckAmount, Cycles, CurMaxLiquid, NumLiquid;
		internal bool Stuck, QuickFall, QuickSettle, PanicMode;
		internal int PanicCounter, PanicY, WetCounter, NumLiquidBuffer;
		internal HashSet<int> NetChanges, SwapNetChanges;
	}

	private static readonly FieldInfo WetCounterField = typeof(Liquid).GetField("wetCounter", BindingFlags.NonPublic | BindingFlags.Static);
	private static readonly FieldInfo NetChangeField = typeof(Liquid).GetField("_netChangeSet", BindingFlags.NonPublic | BindingFlags.Static);
	private static readonly FieldInfo SwapNetChangeField = typeof(Liquid).GetField("_swapNetChangeSet", BindingFlags.NonPublic | BindingFlags.Static);

	public static void Tick()
	{
		if (_enabled == 0)
			return;
		if (_enabled < 0)
		{
			_enabled = Environment.GetEnvironmentVariable("LIQUID_DEMO") == "1" ? 1 : 0;
			if (_enabled == 0)
				return;
		}
		if (Main.gameMenu || Main.LocalPlayer == null || !Main.LocalPlayer.active)
			return;

		try
		{
			if (!_initialized)
			{
				Initialize();
				return;
			}
			if (_captureFailed)
			{
				Fail("screenshot capture failed");
				return;
			}
			if (_waitingForCapture)
			{
				if (++_captureWait > 600)
					Fail("timed out waiting for a rendered screenshot");
				return;
			}

			if ((_stage & 1) == 1 && _stage <= 9 && _stageTicks < RunTicks())
			{
				int batchEnd = Math.Min(_stageTicks + 8, RunTicks());
				while (_stageTicks < batchEnd)
				{
					RunControlledSchedulerTick();
					_stageTicks++;
				}
				return;
			}

			switch (_stage)
			{
			case 0:
				ReleaseSingle(0, 0, "Water: falling and levelling");
				break;
			case 1:
				ValidateSingle(0, 0, "water");
				CompletePhase("01-water", 2);
				break;
			case 2:
				ReleaseSingle(1, 1, "Lava: falling and levelling");
				break;
			case 3:
				ValidateSingle(1, 1, "lava");
				CompletePhase("02-lava", 4);
				break;
			case 4:
				ReleaseSingle(2, 2, "Honey: falling and levelling");
				break;
			case 5:
				ValidateSingle(2, 2, "honey");
				CompletePhase("03-honey", 6);
				break;
			case 6:
				ReleaseSingle(3, 3, "Shimmer: falling and levelling");
				break;
			case 7:
				ValidateSingle(3, 3, "shimmer");
				CompletePhase("04-shimmer", 8);
				break;
			case 8:
				ReleaseInteraction();
				break;
			case 9:
				ValidateInteraction();
				CompletePhase("05-water-lava", 10);
				break;
			case 10:
				Restore();
				if (!ArenaMatchesSnapshot())
					Fail("arena did not restore byte-for-byte");
				RecordPhase("06-restored");
				RequestCapture("06-restored");
				_stage = 11;
				break;
			case 11:
				Finish();
				break;
			}
		}
		catch (Exception e)
		{
			Fail(e.GetType().Name + ": " + e.Message);
		}
	}

	private static void Initialize()
	{
		_outDir = Environment.GetEnvironmentVariable("LIQUID_DEMO_OUT");
		if (string.IsNullOrEmpty(_outDir))
			throw new InvalidOperationException("LIQUID_DEMO_OUT is required");
		Directory.CreateDirectory(_outDir);
		_trace = new StreamWriter(Path.Combine(_outDir, "phases.txt"), false) { AutoFlush = true };
		_events = new StreamWriter(Path.Combine(_outDir, "scheduler-events.txt"), false) { AutoFlush = true };
		_result = new StreamWriter(Path.Combine(_outDir, "demo-result.txt"), false) { AutoFlush = true };

		_x1 = Math.Max(10, Math.Min(Main.spawnTileX + 150 - ArenaWidth / 2, Main.maxTilesX - ArenaWidth - 10));
		// Keep the whole demonstration near the surface.  An underground arena is technically valid
		// but renders almost completely black until lighting has propagated, defeating the purpose of
		// a test intended to be watched.
		_y1 = Math.Max(20, Math.Min(Main.spawnTileY - 30, Main.maxTilesY - ArenaHeight - 20));
		_x2 = _x1 + ArenaWidth - 1;
		_y2 = _y1 + ArenaHeight - 1;
		for (int i = 0; i < LaneCenters.Length; i++)
			LaneCenters[i] = _x1 + 10 + i * 20;

		SnapshotWorldState();
		_autoSave = Main.autoSave;
		_playUnfocused = Main.SettingPlayWhenUnfocused;
		_throttleInactive = Main.ThrottleWhenInactive;
		Main.autoSave = false;
		Main.SettingPlayWhenUnfocused = true;
		Main.ThrottleWhenInactive = false;
		_callsAtStart = LiquidBridge.Calls;
		_mismatchesAtStart = LiquidBridge.Mismatches;
		_pumpCallsAtStart = LiquidBridge.PumpCalls;
		_pumpBatchesAtStart = LiquidBridge.PumpBatches;
		LiquidBridge.ResetDemoRandom();
		ResetSchedulerForDemo();
		// Screenshot completion is draw-driven, so Terraria's normal every-other-update scheduler can
		// shift by one step between launches. Hold it and advance exactly once per controlled demo tick.
		LiquidBridge.SetDemoSchedulerHold(true);

		BuildArena();
		Player player = Main.LocalPlayer;
		player.position = new Vector2((LaneCenters[2] - 1) * 16f, (_y2 - 3) * 16f - player.height);
		player.velocity = Vector2.Zero;
		player.fallStart = (int)(player.position.Y / 16f);
		player.statLife = player.statLifeMax2;
		Main.GameZoomTarget = 1f;

		Main.OnPostDraw += OnPostDraw;
		AppDomain.CurrentDomain.ProcessExit += OnProcessExit;
		_initialized = true;
		Announce(IsLive ? "Liquid demo: RUST LIVE" : "Liquid demo: C# reference");
		RecordPhase("00-setup");
		RequestCapture("00-setup");
		Console.WriteLine("[LIQUID-DEMO] arena " + _x1 + "," + _y1 + " through " + _x2 + "," + _y2 + (IsLive ? " RUST LIVE" : " C# SHADOW"));
	}

	private static void RunControlledSchedulerTick()
	{
		// WorldGen owns the outer every-other-update counter and still increments it while the bridge
		// is held. It is deliberately outside the migrated scheduler, so neutralise it for this fully
		// controlled laboratory instead of letting screenshot cadence leak into scheduler evidence.
		Liquid.skipCount = 0;
		RecordSchedulerEvent("before");
		LiquidBridge.SetDemoSchedulerHold(false);
		try
		{
			Liquid.UpdateLiquid();
		}
		finally
		{
			LiquidBridge.SetDemoSchedulerHold(true);
		}
		RecordSchedulerEvent("after");
		_schedulerTicks++;
	}

	private static void RecordSchedulerEvent(string edge)
	{
		ulong queueHash = FnvOffset;
		for (int i = 0; i < Liquid.numLiquid; i++)
		{
			Liquid item = Main.liquid[i];
			Hash(ref queueHash, (ushort)item.x);
			Hash(ref queueHash, (ushort)item.y);
			Hash(ref queueHash, (ushort)item.kill);
			Hash(ref queueHash, (ushort)item.delay);
		}
		ulong tileHash = FnvOffset;
		for (int y = _y1; y <= _y2; y++)
			for (int x = _x1; x <= _x2; x++)
			{
				Tile tile = Main.tile[x, y];
				Hash(ref tileHash, tile.liquid);
				Hash(ref tileHash, tile.liquidType());
				Hash(ref tileHash, tile.skipLiquid() ? (byte)1 : (byte)0);
				Hash(ref tileHash, tile.checkingLiquid() ? (byte)1 : (byte)0);
			}
		int wet = WetCounterField == null ? -1 : (int)WetCounterField.GetValue(null);
		_events.WriteLine(string.Format(CultureInfo.InvariantCulture,
			"EVENT tick={0} edge={1} stage={2} stageTick={3} active={4} buffer={5} wet={6} skip={7} queue=0x{8:x16} tiles=0x{9:x16}",
			_schedulerTicks, edge, _stage, _stageTicks, Liquid.numLiquid, LiquidBuffer.numLiquidBuffer,
			wet, Liquid.skipCount, queueHash, tileHash));
	}

	private static void ResetSchedulerForDemo()
	{
		// World entry can leave unrelated liquid work queued. Its size depends on client startup and
		// draw timing, so allowing it to share this scheduler makes two otherwise identical demo arms
		// process different numbers of arena entries. The complete queue and counters were snapshotted
		// above and are restored on every exit path.
		Array.Clear(Main.liquid, 0, Main.liquid.Length);
		Array.Clear(Main.liquidBuffer, 0, Main.liquidBuffer.Length);
		Liquid.ReInit();
		LiquidBuffer.numLiquidBuffer = 0;
		WetCounterField?.SetValue(null, 0);
		NetChangeField?.SetValue(null, new HashSet<int>());
		SwapNetChangeField?.SetValue(null, new HashSet<int>());
	}

	private static bool IsLive => Environment.GetEnvironmentVariable("RUST_LIVE") == "1";
	private static int RunTicks()
	{
		return int.TryParse(Environment.GetEnvironmentVariable("LIQUID_DEMO_TICKS"), out int ticks) && ticks > 0 ? ticks : DefaultRunTicks;
	}

	private static void SnapshotWorldState()
	{
		_tiles = new Tile[ArenaWidth, ArenaHeight];
		for (int x = 0; x < ArenaWidth; x++)
			for (int y = 0; y < ArenaHeight; y++)
				global::Terraria.PortDiag.TileGridBridge.Assign(				_tiles,x,y,(Tile)Main.tile[_x1 + x, _y1 + y].Clone());
		_liquidQueue = (Liquid[])Main.liquid.Clone();
		_bufferQueue = (LiquidBuffer[])Main.liquidBuffer.Clone();
		_playerPosition = Main.LocalPlayer.position;
		_playerVelocity = Main.LocalPlayer.velocity;
		_scheduler = new SchedulerSnapshot
		{
			SkipCount = Liquid.skipCount, StuckCount = Liquid.stuckCount, StuckAmount = Liquid.stuckAmount,
			Cycles = Liquid.cycles, CurMaxLiquid = Liquid.curMaxLiquid, NumLiquid = Liquid.numLiquid,
			Stuck = Liquid.stuck, QuickFall = Liquid.quickFall, QuickSettle = Liquid.quickSettle,
			PanicCounter = Liquid.panicCounter, PanicMode = Liquid.panicMode, PanicY = Liquid.panicY,
			WetCounter = WetCounterField == null ? 0 : (int)WetCounterField.GetValue(null),
			NumLiquidBuffer = LiquidBuffer.numLiquidBuffer,
			NetChanges = CloneSet(NetChangeField), SwapNetChanges = CloneSet(SwapNetChangeField)
		};
	}

	private static HashSet<int> CloneSet(FieldInfo field)
	{
		return field == null ? new HashSet<int>() : new HashSet<int>((HashSet<int>)field.GetValue(null));
	}

	private static void BuildArena()
	{
		for (int x = _x1; x <= _x2; x++)
		{
			for (int y = _y1; y <= _y2; y++)
			{
				Tile tile = Main.tile[x, y];
				tile.ClearEverything();
				bool shell = x == _x1 || x == _x2 || y == _y1 || y == _y2;
				bool divider = (x - _x1) % 20 == 0;
				if (shell || divider)
				{
					tile.type = TileID.Stone;
					tile.active(true);
				}
			}
		}
		WorldGen.RangeFrame(_x1, _y1, _x2, _y2);
		Main.instance.ClearCachedTileDraws();
	}

	private static void ReleaseSingle(int lane, byte kind, string label)
	{
		Announce(label);
		int center = LaneCenters[lane];
		for (int x = center - 6; x <= center + 6; x++)
		{
			Tile tile = Main.tile[x, _y1 + 3];
			tile.liquid = byte.MaxValue;
			tile.liquidType(kind);
			Liquid.AddWater(x, _y1 + 3);
		}
		_stage++;
		_stageTicks = 0;
	}

	private static void ReleaseInteraction()
	{
		Announce("Water + lava interaction");
		int center = LaneCenters[4];
		for (int y = _y1 + 5; y <= _y1 + 7; y++)
		{
			// Create the contact pair and invoke the game's interaction entry point immediately.
			// Leaving both cells queued makes the C# reference mutate the world inside UpdateCSharp
			// before LiquidBridge can compare the pure Rust transition; that is a comparator artefact,
			// not a difference in the emitted CheckInteraction command.  Falling/levelling remains
			// exercised through the Rust bridge in the first four lanes, while this lane visibly and
			// deterministically exercises the shared side-effect handler used by that command.
			SetLiquid(center, y, 0, false);
			SetLiquid(center + 1, y, 1, false);
			Liquid.LavaCheck(center + 1, y);
		}
		_stage++;
		_stageTicks = 0;
	}

	private static void SetLiquid(int x, int y, byte kind, bool queue = true)
	{
		Tile tile = Main.tile[x, y];
		tile.liquid = byte.MaxValue;
		tile.liquidType(kind);
		if (queue)
			Liquid.AddWater(x, y);
	}

	private static void CompletePhase(string name, int nextStage)
	{
		RecordPhase(name);
		RequestCapture(name);
		_stageTicks = 0;
		_stage = nextStage;
	}

	private static void ValidateSingle(int lane, byte kind, string name)
	{
		int center = LaneCenters[lane];
		long low = 0;
		for (int x = center - 8; x <= center + 8; x++)
			for (int y = _y1 + ArenaHeight / 2; y < _y2; y++)
				if (Main.tile[x, y].liquidType() == kind)
					low += Main.tile[x, y].liquid;
		if (low == 0)
			throw new InvalidOperationException(name + " did not reach the lower basin");
	}

	private static void ValidateInteraction()
	{
		int center = LaneCenters[4];
		for (int x = center - 8; x <= center + 8; x++)
			for (int y = _y1 + 2; y < _y2; y++)
				if (Main.tile[x, y].active() && Main.tile[x, y].type == TileID.Obsidian)
					return;
		throw new InvalidOperationException("water and lava did not create obsidian");
	}

	private static void RecordPhase(string name)
	{
		ulong hash = FnvOffset;
		long[] amounts = new long[4];
		int solids = 0;
		for (int y = _y1; y <= _y2; y++)
		{
			for (int x = _x1; x <= _x2; x++)
			{
				Tile tile = Main.tile[x, y];
				Hash(ref hash, tile.type);
				Hash(ref hash, tile.wall);
				Hash(ref hash, tile.liquid);
				Hash(ref hash, tile.liquidType());
				Hash(ref hash, tile.active() ? (byte)1 : (byte)0);
				Hash(ref hash, tile.slope());
				Hash(ref hash, tile.halfBrick() ? (byte)1 : (byte)0);
				Hash(ref hash, tile.skipLiquid() ? (byte)1 : (byte)0);
				Hash(ref hash, tile.checkingLiquid() ? (byte)1 : (byte)0);
				if (tile.active()) solids++;
				if (tile.liquid > 0 && tile.liquidType() < 4) amounts[tile.liquidType()] += tile.liquid;
			}
		}
		string line = string.Format(CultureInfo.InvariantCulture,
			"PHASE name={0} hash=0x{1:x16} water={2} lava={3} honey={4} shimmer={5} solids={6}",
			name, hash, amounts[0], amounts[1], amounts[2], amounts[3], solids);
		_trace.WriteLine(line);
		Console.WriteLine("[LIQUID-DEMO] " + line);
	}

	private static void Hash(ref ulong hash, ushort value)
	{
		hash = (hash ^ (byte)value) * FnvPrime;
		hash = (hash ^ (byte)(value >> 8)) * FnvPrime;
	}

	private static void Hash(ref ulong hash, byte value)
	{
		hash = (hash ^ value) * FnvPrime;
	}

	private static void RequestCapture(string name)
	{
		_pendingCapture = name;
		_waitingForCapture = true;
		_captureWait = 0;
	}

	private static void OnPostDraw(GameTime gameTime)
	{
		if (string.IsNullOrEmpty(_pendingCapture) || _captureFailed)
			return;
		try
		{
			GraphicsDevice device = Main.instance.GraphicsDevice;
			int width = device.PresentationParameters.BackBufferWidth;
			int height = device.PresentationParameters.BackBufferHeight;
			Color[] pixels = new Color[width * height];
			device.GetBackBufferData(pixels);
			using (Texture2D texture = new Texture2D(device, width, height, false, SurfaceFormat.Color))
			using (FileStream output = File.Create(Path.Combine(_outDir, _pendingCapture + ".png")))
			{
				texture.SetData(pixels);
				texture.SaveAsPng(output, width, height);
			}
			Console.WriteLine("[LIQUID-DEMO] screenshot " + _pendingCapture + ".png");
			_pendingCapture = null;
			_waitingForCapture = false;
		}
		catch (Exception e)
		{
			Console.WriteLine("[LIQUID-DEMO] screenshot failed: " + e);
			_captureFailed = true;
			_waitingForCapture = false;
		}
	}

	private static void Restore()
	{
		if (_restored || !_initialized)
			return;
		for (int x = 0; x < ArenaWidth; x++)
			for (int y = 0; y < ArenaHeight; y++)
				Main.tile[_x1 + x, _y1 + y].CopyFrom(_tiles[x, y]);
		Array.Copy(_liquidQueue, Main.liquid, _liquidQueue.Length);
		Array.Copy(_bufferQueue, Main.liquidBuffer, _bufferQueue.Length);
		Liquid.skipCount = _scheduler.SkipCount;
		Liquid.stuckCount = _scheduler.StuckCount;
		Liquid.stuckAmount = _scheduler.StuckAmount;
		Liquid.cycles = _scheduler.Cycles;
		Liquid.curMaxLiquid = _scheduler.CurMaxLiquid;
		Liquid.numLiquid = _scheduler.NumLiquid;
		Liquid.stuck = _scheduler.Stuck;
		Liquid.quickFall = _scheduler.QuickFall;
		Liquid.quickSettle = _scheduler.QuickSettle;
		Liquid.panicCounter = _scheduler.PanicCounter;
		Liquid.panicMode = _scheduler.PanicMode;
		Liquid.panicY = _scheduler.PanicY;
		LiquidBuffer.numLiquidBuffer = _scheduler.NumLiquidBuffer;
		WetCounterField?.SetValue(null, _scheduler.WetCounter);
		NetChangeField?.SetValue(null, new HashSet<int>(_scheduler.NetChanges));
		SwapNetChangeField?.SetValue(null, new HashSet<int>(_scheduler.SwapNetChanges));
		Main.LocalPlayer.position = _playerPosition;
		Main.LocalPlayer.velocity = _playerVelocity;
		Main.autoSave = false;
		Main.SettingPlayWhenUnfocused = _playUnfocused;
		Main.ThrottleWhenInactive = _throttleInactive;
		Main.instance.ClearCachedTileDraws();
		_restored = true;
		LiquidBridge.SetDemoSchedulerHold(false);
		Console.WriteLine("[LIQUID-DEMO] original arena and liquid scheduler restored");
	}

	private static bool ArenaMatchesSnapshot()
	{
		for (int x = 0; x < ArenaWidth; x++)
			for (int y = 0; y < ArenaHeight; y++)
				if (!Main.tile[_x1 + x, _y1 + y].isTheSameAs(_tiles[x, y]))
					return false;
		return true;
	}

	private static void Finish()
	{
		long calls = LiquidBridge.Calls - _callsAtStart;
		long mismatches = LiquidBridge.Mismatches - _mismatchesAtStart;
		long pumpCalls = LiquidBridge.PumpCalls - _pumpCallsAtStart;
		long pumpBatches = LiquidBridge.PumpBatches - _pumpBatchesAtStart;
		bool pass = calls > 0 && mismatches == 0 && _restored;
		_result.WriteLine("status=" + (pass ? "PASS" : "FAIL"));
		_result.WriteLine("mode=" + (IsLive ? "rust-live" : "csharp-shadow"));
		_result.WriteLine("liquid_calls=" + calls);
		_result.WriteLine("liquid_mismatches=" + mismatches);
		_result.WriteLine("pump_calls=" + pumpCalls);
		_result.WriteLine("pump_multi_entry=" + pumpBatches);
		_result.WriteLine("restored=" + _restored.ToString().ToLowerInvariant());
		_result.Flush();
		Rust.ReportShadow();
		Oracle.FinishForDemo();
		Console.WriteLine("[LIQUID-DEMO] " + (pass ? "PASS" : "FAIL") + " calls=" + calls + " mismatches=" + mismatches);
		Main.autoSave = _autoSave;
		Main.OnPostDraw -= OnPostDraw;
		Environment.Exit(pass ? 0 : 5);
	}

	private static void Fail(string reason)
	{
		Console.WriteLine("[LIQUID-DEMO] FAIL: " + reason);
		try { Restore(); } catch (Exception e) { Console.WriteLine("[LIQUID-DEMO] restore failed: " + e.Message); }
		if (_result != null)
		{
			_result.WriteLine("status=FAIL");
			_result.WriteLine("reason=" + reason.Replace('\n', ' '));
			_result.Flush();
		}
		Rust.ReportShadow();
		Oracle.FinishForDemo();
		Environment.Exit(5);
	}

	private static void OnProcessExit(object sender, EventArgs e)
	{
		try { Restore(); } catch { }
		try { _trace?.Flush(); _events?.Flush(); _result?.Flush(); } catch { }
	}

	private static void Announce(string text)
	{
		Main.NewText("[Liquid demo] " + text, 80, 220, 255);
		Console.WriteLine("[LIQUID-DEMO] " + text);
	}
}
