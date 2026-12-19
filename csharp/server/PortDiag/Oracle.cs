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
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Security.Cryptography;
using Microsoft.Xna.Framework;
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
	///
	/// Plan 72, 10a.1: the same gate applies when `TRS_HOST_PORT` is set (the headless host that the native client
	/// ticks over the transport, HostTransport.cs). The native client connects before any player exists, so the host
	/// must tick without one. Without `TRS_HOST_PORT` and `ORACLE_HASH` the answer is unchanged (false).
	public static bool ForceUpdate()
	{
		if (_force == -1)
		{
			_force = (PortDiagEnv.Get("ORACLE_HASH") != null || PortDiagEnv.Get("TRS_HOST_PORT") != null) ? 1 : 0;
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
		ProjectileDefaultsGenerator.RunIfRequested();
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
		// ABI 38 (plan 59 step 4): the item pump's readiness, once (its self-check under ITEM_PUMP_SELFCHECK=1).
		ItemBridge.StartupOnce();
		_tick++;
		Activity();
		int mirrorX = Math.Max(0, _rectX), mirrorY = Math.Max(0, _rectY);
		int mirrorW = Math.Max(0, Math.Min(Main.maxTilesX, _rectX + _rectW) - mirrorX);
		int mirrorH = Math.Max(0, Math.Min(Main.maxTilesY, _rectY + _rectH) - mirrorY);
		TileGridBridge.CompareRegion(mirrorX, mirrorY, mirrorW, mirrorH, _tick);
		// The projectile fixtures of the first ticks run synthetic entities; their lights are not game play.
		LightRecorder.Suppressed = true;
		try { ProjectileBridge.SnapshotTick(_tick); } finally { LightRecorder.Suppressed = false; }
		if (SimHost.On) SimEffects.DiscardPending();
		ProjectileBridge.AiCensusTick(_tick);
		NpcBridge.AiCensusTick(_tick);
		Emit();
		GameplayTrace.Tick(_tick);
		WorldTablesDump.Run();
		WorldFramesDump.Run();
		WorldLightDump.Run();
TreePaintDump.Run();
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
			PlayerCensus.Report();
			LightSweep.Report();
			ItemCensus.Report();
			ChestCensus.Report();
			if (SimHost.On) { Console.WriteLine(SimHost.Summary()); SimSnapshotSweep.Report(); }
			GameplayTrace.Close();
			SpatialReport.Report();
			LootBridge.Report();
			DropBridge.Report();
			Close();
			Environment.Exit(0);
		}
	}

	private static int Setting(string name, int fallback)
	{
		if (!int.TryParse(PortDiagEnv.Get(name), out var v) || v < 1)
		{
			return fallback;
		}
		return v;
	}

	private static void Init()
	{
		_enabled = 0;
		string path = PortDiagEnv.Get("ORACLE_HASH");
		if (string.IsNullOrEmpty(path))
		{
			return;
		}
		int.TryParse(PortDiagEnv.Get("ORACLE_TICKS"), out _limit);
		_rectX = Main.spawnTileX - 32;
		_rectY = Main.spawnTileY - 32;
		_rectW = 64;
		_rectH = 64;
		string rect = PortDiagEnv.Get("ORACLE_RECT");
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
		if(PortDiagEnv.Get("PROJECTILE_AI_ONLY") == "1")
		{
			LightRecorder.Suppressed = true;
			ProjectileBridge.AiDispatchSweep();
			LightRecorder.Suppressed = false;
			_enabled = 1;
			Console.WriteLine("[ORACLE] projectile AI-only fixture mode, " + (_limit > 0 ? _limit : 1) + " tick(s)");
			return;
		}
		// Plan 69, 7g6: the start-up self-checks run synthetic entities; their lights are not game play.
		LightRecorder.Suppressed = true;
		TileGridBridge.SelfTest(Math.Max(0, _rectX), Math.Max(0, _rectY));
		TileGridOwnershipSweep();
		ProjectileBridge.DefaultsSweep();
		ProjectileBridge.LifecycleSweep();
		ProjectileBridge.KillCommonSweep();
		ProjectileBridge.BombPrepareSweep();
		SolidCollisionSweep();
		SolidTilesSweep();
		EmptyTileSweep();
		WorldPointSolidSweep();
		WorldGenSolidTileSweep();
		CanHitSweep();
		LineSightSweep();
		LiquidContactSweep();
		WaterCollisionSweep();
		MovementCollisionSweep();
		CollisionSearchSweep();
		AnyAdvancedCollisionSweep();
		CollisionCompleteSweep();
		UnifiedRandomSweep();
		LiquidBridge.SyntheticSweep();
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
		LightRecorder.Suppressed = false;
		_enabled = 1;
		Console.WriteLine("[ORACLE] recording to " + path + ", rect " + _rectX + "," + _rectY + "," + _rectW + "x" + _rectH + (_limit > 0 ? (", " + _limit + " ticks") : ""));
	}

	private static void TileGridOwnershipSweep()
	{
		if (!TileGridBridge.On) return;
		int x=Math.Max(4,Math.Min(Main.maxTilesX-6,_rectX+2)), y=Math.Max(4,Math.Min(Main.maxTilesY-45,_rectY+2));
		Tile savedA=Main.tile[x,y], savedB=Main.tile[x+1,y];
		string stage="start";
		long reads=TileGridOwnershipBridge.Reads,writes=TileGridOwnershipBridge.HostWrites,rust=TileGridOwnershipBridge.RustWrites,binds=TileGridOwnershipBridge.AliasBinds,unbinds=TileGridOwnershipBridge.AliasUnbinds,drains=TileGridOwnershipBridge.Drains,miss=TileGridOwnershipBridge.Mismatches;
		try
		{
			stage="stale";var first=new Tile(); first.type=17; first.wall=23; TileGridBridge.Assign(Main.tile,x,y,first);
			Tile stale=first; TileGridBridge.Assign(Main.tile,x,y,new Tile());
			if(stale.type!=17||stale.wall!=23)throw new InvalidOperationException("tile owner stale reference changed after replacement");
			stage="alias-bind";var shared=new Tile(); shared.type=41; shared.liquid=77; TileGridBridge.Assign(Main.tile,x,y,shared); TileGridBridge.Assign(Main.tile,x+1,y,shared);
			shared.wall=91;
			int index=x*Main.tile.GetLength(1)+y;
			var native=TileGridBridge.ReadRecord(index,false);native.Type=314;native.Liquid=199;native.Present=1;
			stage="alias-native";TileGridBridge.NativeWriteForTest(index,native);TileGridBridge.DrainNativeChanges();
			if(Main.tile[x,y].type!=314||Main.tile[x+1,y].type!=314||Main.tile[x,y].liquid!=199)throw new InvalidOperationException("tile owner alias/native propagation failed");
			stage="alias-detach";TileGridBridge.Assign(Main.tile,x+1,y,new Tile());
			native.Type=271;TileGridBridge.NativeWriteForTest(index,native);TileGridBridge.DrainNativeChanges();
			if(Main.tile[x,y].type!=271||Main.tile[x+1,y].type==271)throw new InvalidOperationException("tile owner alias detach failed");
			stage="presence-create";TileGridBridge.Assign(Main.tile,x,y,null);
			native.Type=99;native.Present=1;TileGridBridge.NativeWriteForTest(index,native);TileGridBridge.DrainNativeChanges();
			if(Main.tile[x,y]==null||Main.tile[x,y].type!=99)throw new InvalidOperationException("tile owner native presence creation failed");
			stage="presence-remove";TileGridBridge.NativeWriteForTest(index,default);TileGridBridge.DrainNativeChanges();
			if(Main.tile[x,y]!=null)throw new InvalidOperationException("tile owner native presence removal failed");
			stage="clone";var detached=new Tile();detached.type=555;var clone=(Tile)detached.Clone();if(clone.type!=555)throw new InvalidOperationException("tile owner detached clone failed");
		}
		catch(Exception e){throw new InvalidOperationException("tile owner sweep stage="+stage,e);}
		finally { TileGridBridge.Assign(Main.tile,x,y,savedA);TileGridBridge.Assign(Main.tile,x+1,y,savedB); }
		TileGridOwnershipBridge.RecordCoverage(6,8);
		long rd=TileGridOwnershipBridge.Reads-reads,wr=TileGridOwnershipBridge.HostWrites-writes,rw=TileGridOwnershipBridge.RustWrites-rust,ab=TileGridOwnershipBridge.AliasBinds-binds,au=TileGridOwnershipBridge.AliasUnbinds-unbinds,dr=TileGridOwnershipBridge.Drains-drains,mm=TileGridOwnershipBridge.Mismatches-miss;
		if(wr==0||rw<4||ab==0||au==0||dr<4||mm!=0)throw new InvalidOperationException("tile owner sweep coverage="+rd+","+wr+","+rw+","+ab+","+au+","+dr+" mismatches="+mm);
		Console.WriteLine("[ORACLE] tile-grid ownership sweep: reads="+rd+" hostWrites="+wr+" rustWrites="+rw+" alias="+ab+"/"+au+" drains="+dr+", 0 mismatches, slots restored");
	}

	private static void SolidCollisionSweep()
	{
		if (!TileGridBridge.On)
		{
			return;
		}
		int solidType = -1, solidTopType = -1, platformType = -1;
		int ruleCount = Math.Min(Math.Min(Main.tileSolid.Length, Main.tileSolidTop.Length), Terraria.ID.TileID.Sets.Platforms.Length);
		for (int i = 0; i < ruleCount; i++)
		{
			if (solidType < 0 && Main.tileSolid[i] && !Main.tileSolidTop[i]) solidType = i;
			if (solidTopType < 0 && Main.tileSolidTop[i] && !Terraria.ID.TileID.Sets.Platforms[i]) solidTopType = i;
			if (platformType < 0 && Terraria.ID.TileID.Sets.Platforms[i]) platformType = i;
		}
		if (solidType < 0 || solidTopType < 0 || platformType < 0) throw new InvalidOperationException("SolidCollision sweep could not find reviewed rule types");
		int x = Math.Max(4, Math.Min(Main.maxTilesX - 5, _rectX + 10));
		int y = Math.Max(4, Math.Min(Main.maxTilesY - 45, _rectY + 10));
		Tile[,] saved = new Tile[6, 6];
		long calls = SolidCollisionBridge.Calls, mismatches = SolidCollisionBridge.Mismatches;
		long topCalls = SolidCollisionBridge.TopCalls, topMismatches = SolidCollisionBridge.TopMismatches;
		try
		{
			for (int dx = -2; dx <= 3; dx++) for (int dy = -2; dy <= 3; dy++)
			{
				TileGridBridge.Assign(saved, dx + 2, dy + 2, Main.tile[x + dx, y + dy]);
				TileGridBridge.Assign(Main.tile, x + dx, y + dy, new Tile());
			}
			Tile probe = Main.tile[x, y];
			probe.type = (ushort)solidType;
			probe.active(active: true);
			void Expect(bool expected, float px, float py, int width, int height, string name)
			{
				bool actual = Terraria.Collision.SolidCollision(new Microsoft.Xna.Framework.Vector2(px, py), width, height);
				if (actual != expected) throw new InvalidOperationException("SolidCollision sweep " + name + " expected=" + expected + " actual=" + actual);
			}
			void ExpectTop(bool expected, bool acceptTopSurfaces, float px, float py, int width, int height, string name)
			{
				bool actual = Terraria.Collision.SolidCollision(new Microsoft.Xna.Framework.Vector2(px, py), width, height, acceptTopSurfaces);
				if (actual != expected) throw new InvalidOperationException("SolidCollision top sweep " + name + " expected=" + expected + " actual=" + actual);
			}
			Expect(true, x * 16f, y * 16f, 16, 16, "full overlap");
			Expect(false, (x - 1) * 16f, y * 16f, 16, 16, "strict edge");
			probe.halfBrick(halfBrick: true);
			Expect(false, x * 16f, y * 16f, 16, 8, "half-brick upper half");
			Expect(true, x * 16f, y * 16f + 8f, 16, 8, "half-brick lower half");
			probe.halfBrick(halfBrick: false);
			probe.inActive(inActive: true);
			Expect(false, x * 16f, y * 16f, 16, 16, "actuated");
			probe.inActive(inActive: false);
			probe.type = (ushort)solidTopType;
			Expect(false, x * 16f, y * 16f, 16, 16, "solid-top excluded");

			probe.type = (ushort)solidType;
			ExpectTop(true, false, x * 16f, y * 16f, 16, 16, "ordinary solid without tops");
			ExpectTop(true, true, x * 16f, y * 16f, 16, 16, "ordinary solid with tops");
			ExpectTop(false, true, (x - 1) * 16f, y * 16f, 16, 16, "strict edge");
			probe.halfBrick(halfBrick: true);
			ExpectTop(false, true, x * 16f, y * 16f, 16, 8, "half-brick upper half");
			ExpectTop(true, true, x * 16f, y * 16f + 8f, 16, 8, "half-brick lower half");
			probe.halfBrick(halfBrick: false);
			probe.inActive(inActive: true);
			ExpectTop(false, true, x * 16f, y * 16f, 16, 16, "actuated");
			probe.inActive(inActive: false);

			probe.type = (ushort)solidTopType;
			probe.frameY = 0;
			ExpectTop(false, false, x * 16f, y * 16f, 16, 16, "solid-top rejected");
			ExpectTop(true, true, x * 16f, y * 16f, 16, 16, "solid-top accepted");
			probe.frameY = 18;
			ExpectTop(false, true, x * 16f, y * 16f, 16, 16, "solid-top lower frame rejected");

			probe.type = (ushort)platformType;
			probe.frameY = 0;
			int platformWidth = Terraria.ObjectData.TileObjectData.PlatformFrameWidth();
			probe.frameX = (short)(12 * platformWidth);
			ExpectTop(false, false, x * 16f, y * 16f, 16, 16, "platform rejected without tops");
			ExpectTop(true, true, x * 16f, y * 16f, 16, 16, "proper platform frame accepted");
			probe.frameX = (short)(8 * platformWidth);
			ExpectTop(false, true, x * 16f, y * 16f, 16, 16, "improper platform frame rejected");
		}
		finally
		{
			for (int dx = -2; dx <= 3; dx++) for (int dy = -2; dy <= 3; dy++)
				TileGridBridge.Assign(Main.tile, x + dx, y + dy, saved[dx + 2, dy + 2]);
		}
		long made = SolidCollisionBridge.Calls - calls;
		long missed = SolidCollisionBridge.Mismatches - mismatches;
		long topMade = SolidCollisionBridge.TopCalls - topCalls;
		long topMissed = SolidCollisionBridge.TopMismatches - topMismatches;
		if (made != 6 || missed != 0) throw new InvalidOperationException("SolidCollision sweep bridge calls=" + made + " mismatches=" + missed);
		if (topMade != 12 || topMissed != 0) throw new InvalidOperationException("SolidCollision top sweep bridge calls=" + topMade + " mismatches=" + topMissed);
		Console.WriteLine("[ORACLE] SolidCollision native-grid sweep: " + made + " base cases and " + topMade + " top-surface cases, 0 mismatches, test area restored");
	}

	private static void SolidTilesSweep()
	{
		if (!TileGridBridge.On) return;
		int solidType = -1, solidTopType = -1;
		for (int i = 0; i < Math.Min(Main.tileSolid.Length, Main.tileSolidTop.Length); i++)
		{
			if (solidType < 0 && Main.tileSolid[i] && !Main.tileSolidTop[i]) solidType = i;
			if (solidTopType < 0 && Main.tileSolidTop[i]) solidTopType = i;
		}
		if (solidType < 0 || solidTopType < 0) throw new InvalidOperationException("SolidTiles sweep could not find reviewed rule types");
		int x = Math.Max(4, Math.Min(Main.maxTilesX - 5, _rectX + 20));
		int y = Math.Max(4, Math.Min(Main.maxTilesY - 45, _rectY + 20));
		Tile[,] saved = new Tile[6, 6];
		long calls = SolidTilesBridge.Calls, mismatches = SolidTilesBridge.Mismatches;
		long topCalls = SolidTilesBridge.TopCalls, topMismatches = SolidTilesBridge.TopMismatches;
		long fullCalls = SolidTilesBridge.FullCalls, fullMismatches = SolidTilesBridge.FullMismatches;
		try
		{
			for (int dx = -2; dx <= 3; dx++) for (int dy = -2; dy <= 3; dy++)
			{
				TileGridBridge.Assign(saved, dx + 2, dy + 2, Main.tile[x + dx, y + dy]);
				TileGridBridge.Assign(Main.tile, x + dx, y + dy, new Tile());
			}
			Tile probe = Main.tile[x, y];
			probe.type = (ushort)solidType;
			probe.active(active: true);
			void Expect(bool expected, int x0, int x1, int y0, int y1, string name)
			{
				bool actual = Terraria.Collision.SolidTiles(x0, x1, y0, y1);
				if (actual != expected) throw new InvalidOperationException("SolidTiles sweep " + name + " expected=" + expected + " actual=" + actual);
			}
			void ExpectTop(bool expected, bool allowTop, string name)
			{
				bool actual = Terraria.Collision.SolidTiles(x, x, y, y, allowTop);
				if (actual != expected) throw new InvalidOperationException("SolidTiles top sweep " + name + " expected=" + expected + " actual=" + actual);
			}
			void ExpectFull(bool expected, Microsoft.Xna.Framework.Vector2 position, Microsoft.Xna.Framework.Vector2 size, string name)
			{
				bool actual = Terraria.Collision.SolidFullTiles(position, size);
				if (actual != expected) throw new InvalidOperationException("SolidFullTiles sweep " + name + " expected=" + expected + " actual=" + actual);
			}

			Expect(true, x, x, y, y, "ordinary solid");
			probe.active(active: false);
			Expect(false, x, x, y, y, "inactive");
			probe.active(active: true);
			probe.inActive(inActive: true);
			Expect(false, x, x, y, y, "actuated");
			probe.inActive(inActive: false);
			probe.type = (ushort)solidTopType;
			Expect(false, x, x, y, y, "solid-top excluded");
			Expect(false, x, x - 1, y, y, "reversed range");
			Expect(true, -1, x, y, y, "outside world");
			TileGridBridge.Assign(Main.tile, x, y, null);
			Expect(false, x, x, y, y, "null cell");
			probe = new Tile(); probe.type = (ushort)solidType; probe.active(active: true);
			TileGridBridge.Assign(Main.tile, x, y, probe);
			bool versatile = Terraria.Collision.SolidTilesVersatile(x + 1, x, y, y);
			if (!versatile) throw new InvalidOperationException("SolidTilesVersatile reversed range expected=true actual=false");

			probe.type = (ushort)solidTopType;
			probe.frameY = 0;
			ExpectTop(false, false, "solid-top disabled");
			ExpectTop(true, true, "solid-top enabled");
			probe.frameY = 18;
			ExpectTop(false, true, "solid-top lower frame");
			probe.type = (ushort)solidType;
			ExpectTop(true, true, "ordinary solid");
			bool topOutside = Terraria.Collision.SolidTiles(-1, x, y, y, true);
			if (!topOutside) throw new InvalidOperationException("SolidTiles top outside-world expected=true actual=false");

			Microsoft.Xna.Framework.Vector2 position = new Microsoft.Xna.Framework.Vector2(x * 16f, y * 16f);
			Microsoft.Xna.Framework.Vector2 size = new Microsoft.Xna.Framework.Vector2(16f, 16f);
			ExpectFull(true, position, size, "ordinary full block");
			probe.halfBrick(halfBrick: true);
			ExpectFull(false, position, size, "half brick");
			probe.halfBrick(halfBrick: false);
			for (byte slope = 1; slope <= 4; slope++)
			{
				probe.slope(slope);
				ExpectFull(false, position, size, "slope " + slope);
			}
			probe.slope(0);
			probe.inActive(inActive: true);
			ExpectFull(false, position, size, "actuated");
			probe.inActive(inActive: false);
			probe.type = (ushort)solidTopType;
			ExpectFull(false, position, size, "solid-top");
			TileGridBridge.Assign(Main.tile, x, y, null);
			ExpectFull(false, position, size, "null cell");
			ExpectFull(false, position, Microsoft.Xna.Framework.Vector2.Zero, "zero size");
		}
		finally
		{
			for (int dx = -2; dx <= 3; dx++) for (int dy = -2; dy <= 3; dy++)
				TileGridBridge.Assign(Main.tile, x + dx, y + dy, saved[dx + 2, dy + 2]);
		}
		long made = SolidTilesBridge.Calls - calls, missed = SolidTilesBridge.Mismatches - mismatches;
		long topMade = SolidTilesBridge.TopCalls - topCalls, topMissed = SolidTilesBridge.TopMismatches - topMismatches;
		long fullMade = SolidTilesBridge.FullCalls - fullCalls, fullMissed = SolidTilesBridge.FullMismatches - fullMismatches;
		if (made != 8 || missed != 0) throw new InvalidOperationException("SolidTiles sweep calls=" + made + " mismatches=" + missed);
		if (topMade != 5 || topMissed != 0) throw new InvalidOperationException("SolidTiles top sweep calls=" + topMade + " mismatches=" + topMissed);
		if (fullMade != 10 || fullMissed != 0) throw new InvalidOperationException("SolidFullTiles sweep calls=" + fullMade + " mismatches=" + fullMissed);
		Console.WriteLine("[ORACLE] SolidTiles native-grid sweep: " + made + " base, " + topMade + " top-surface and " + fullMade + " full-block cases, 0 mismatches, test area restored");
	}

	private static void EmptyTileSweep()
	{
		if (!TileGridBridge.On) return;
		int playerIndex = -1, npcIndex = -1;
		for (int i = 254; i >= 0; i--) if (!Main.player[i].active) { playerIndex = i; break; }
		for (int i = Main.maxNPCs - 1; i >= 0; i--) if (!Main.npc[i].active) { npcIndex = i; break; }
		if (playerIndex < 0 || npcIndex < 0) throw new InvalidOperationException("EmptyTile sweep requires one inactive player and NPC slot");

		bool Occupied(int tileX, int tileY)
		{
			var target = new Microsoft.Xna.Framework.Rectangle(tileX * 16, tileY * 16, 16, 16);
			for (int i = 0; i < 255; i++)
			{
				Player player = Main.player[i];
				if (player.active && !player.dead && !player.ghost && target.Intersects(new Microsoft.Xna.Framework.Rectangle((int)player.position.X, (int)player.position.Y, player.width, player.height))) return true;
			}
			for (int i = 0; i < Main.maxNPCs; i++)
			{
				NPC npc = Main.npc[i];
				if (npc.active && target.Intersects(new Microsoft.Xna.Framework.Rectangle((int)npc.position.X, (int)npc.position.Y, npc.width, npc.height))) return true;
			}
			return false;
		}

		int x = -1, y = -1;
		for (int dy = 8; dy < 56 && x < 0; dy++) for (int dx = 8; dx < 56; dx++)
		{
			int candidateX = Math.Max(2, Math.Min(Main.maxTilesX - 3, _rectX + dx));
			int candidateY = Math.Max(2, Math.Min(Main.maxTilesY - 3, _rectY + dy));
			if (!Occupied(candidateX, candidateY)) { x = candidateX; y = candidateY; break; }
		}
		if (x < 0) throw new InvalidOperationException("EmptyTile sweep could not find an unoccupied test cell");

		Player testPlayer = Main.player[playerIndex];
		NPC testNpc = Main.npc[npcIndex];
		Tile savedTile = Main.tile[x, y];
		var playerPosition = testPlayer.position; int playerWidth = testPlayer.width, playerHeight = testPlayer.height; bool playerActive = testPlayer.active, playerDead = testPlayer.dead, playerGhost = testPlayer.ghost;
		var npcPosition = testNpc.position; int npcWidth = testNpc.width, npcHeight = testNpc.height; bool npcActive = testNpc.active;
		long calls = EmptyTileBridge.Calls, mismatches = EmptyTileBridge.Mismatches;
		try
		{
			Tile probe = new Tile();
			TileGridBridge.Assign(Main.tile, x, y, probe);
			void Expect(bool expected, bool ignoreTiles, string name)
			{
				bool actual = Terraria.Collision.EmptyTile(x, y, ignoreTiles);
				if (actual != expected) throw new InvalidOperationException("EmptyTile sweep " + name + " expected=" + expected + " actual=" + actual);
			}

			Expect(true, false, "empty cell");
			probe.active(active: true);
			Expect(false, false, "active tile");
			probe.inActive(inActive: true);
			Expect(false, false, "actuated active tile");
			Expect(true, true, "ignored tile");
			probe.active(active: false); probe.inActive(inActive: false);

			testPlayer.position = new Microsoft.Xna.Framework.Vector2(x * 16, y * 16); testPlayer.width = 16; testPlayer.height = 16; testPlayer.active = true; testPlayer.dead = false; testPlayer.ghost = false;
			Expect(false, false, "live player overlap");
			testPlayer.dead = true; Expect(true, false, "dead player ignored");
			testPlayer.dead = false; testPlayer.ghost = true; Expect(true, false, "ghost player ignored");
			testPlayer.ghost = false; testPlayer.active = false; Expect(true, false, "inactive player ignored");
			testPlayer.active = true; testPlayer.position = new Microsoft.Xna.Framework.Vector2((x + 1) * 16, y * 16); Expect(true, false, "player strict edge");
			testPlayer.active = false;

			testNpc.position = new Microsoft.Xna.Framework.Vector2(x * 16, y * 16); testNpc.width = 16; testNpc.height = 16; testNpc.active = true;
			Expect(false, false, "active NPC overlap");
			testNpc.active = false; Expect(true, false, "inactive NPC ignored");
			testNpc.active = true; testNpc.position = new Microsoft.Xna.Framework.Vector2((x + 1) * 16, y * 16); Expect(true, false, "NPC strict edge");
		}
		finally
		{
			TileGridBridge.Assign(Main.tile, x, y, savedTile);
			testPlayer.position = playerPosition; testPlayer.width = playerWidth; testPlayer.height = playerHeight; testPlayer.dead = playerDead; testPlayer.ghost = playerGhost; testPlayer.active = playerActive;
			testNpc.position = npcPosition; testNpc.width = npcWidth; testNpc.height = npcHeight; testNpc.active = npcActive;
		}
		long made = EmptyTileBridge.Calls - calls, missed = EmptyTileBridge.Mismatches - mismatches;
		if (made != 12 || missed != 0) throw new InvalidOperationException("EmptyTile sweep calls=" + made + " mismatches=" + missed);
		Console.WriteLine("[ORACLE] EmptyTile native-grid sweep: " + made + " tile/player/NPC cases, 0 mismatches, test state restored");
	}

	private static void WorldPointSolidSweep()
	{
		if (!TileGridBridge.On) return;
		int solidType = -1, nonSolidType = -1, platformType = -1;
		int ruleCount = Math.Min(Math.Min(Main.tileSolid.Length, Main.tileSolidTop.Length), Terraria.ID.TileID.Sets.Platforms.Length);
		for (int i = 0; i < ruleCount; i++)
		{
			if (solidType < 0 && Main.tileSolid[i] && !Terraria.ID.TileID.Sets.Platforms[i] && i != 380) solidType = i;
			if (nonSolidType < 0 && !Main.tileSolid[i]) nonSolidType = i;
			if (platformType < 0 && Main.tileSolid[i] && Terraria.ID.TileID.Sets.Platforms[i]) platformType = i;
		}
		if (solidType < 0 || nonSolidType < 0 || platformType < 0 || Terraria.ID.TileID.Count < 380 || !Main.tileSolid[380])
			throw new InvalidOperationException("IsWorldPointSolid sweep could not find reviewed rule types");

		int x = Math.Max(3, Math.Min(Main.maxTilesX - 4, _rectX + 14));
		int y = Math.Max(3, Math.Min(Main.maxTilesY - 4, _rectY + 14));
		Tile[,] saved = new Tile[3, 3];
		long calls = WorldPointSolidBridge.Calls, mismatches = WorldPointSolidBridge.Mismatches;
		int expectedCalls = 0;
		try
		{
			for (int dx = -1; dx <= 1; dx++) for (int dy = -1; dy <= 1; dy++)
			{
				TileGridBridge.Assign(saved, dx + 1, dy + 1, Main.tile[x + dx, y + dy]);
				TileGridBridge.Assign(Main.tile, x + dx, y + dy, new Tile());
			}
			void Expect(bool expected, float px, float py, bool treatPlatformsAsNonSolid, string name)
			{
				expectedCalls++;
				bool actual = Terraria.Collision.IsWorldPointSolid(new Microsoft.Xna.Framework.Vector2(px, py), treatPlatformsAsNonSolid);
				if (actual != expected) throw new InvalidOperationException("IsWorldPointSolid sweep " + name + " expected=" + expected + " actual=" + actual);
			}

			TileGridBridge.Assign(Main.tile, x, y, null);
			Expect(false, x * 16f, y * 16f, false, "null tile");
			Tile probe = new Tile();
			TileGridBridge.Assign(Main.tile, x, y, probe);
			probe.type = (ushort)solidType;
			Expect(false, x * 16f, y * 16f, false, "inactive tile");
			probe.active(active: true);
			Expect(true, x * 16f, y * 16f, false, "full block top-left");
			Expect(true, x * 16f + 15.5f, y * 16f + 15.5f, false, "full block inner edge");
			Expect(false, (x + 1) * 16f, y * 16f, false, "coordinate boundary selects neighbor");
			probe.inActive(inActive: true);
			Expect(false, x * 16f + 8f, y * 16f + 8f, false, "actuated tile");
			probe.inActive(inActive: false);
			probe.type = (ushort)nonSolidType;
			Expect(false, x * 16f + 8f, y * 16f + 8f, false, "non-solid tile");
			probe.type = (ushort)solidType;

			probe.halfBrick(halfBrick: true);
			Expect(false, x * 16f + 4f, y * 16f + 7.999f, false, "half-brick upper half");
			Expect(true, x * 16f + 4f, y * 16f + 8f, false, "half-brick top edge");
			probe.halfBrick(halfBrick: false);

			void Slope(byte slope, float yesX, float yesY, float noX, float noY)
			{
				probe.slope(slope);
				Expect(true, x * 16f + yesX, y * 16f + yesY, false, "slope " + slope + " accepted point");
				Expect(false, x * 16f + noX, y * 16f + noY, false, "slope " + slope + " rejected point");
			}
			Slope(1, 4f, 8f, 12f, 4f);
			Slope(2, 8f, 8f, 4f, 4f);
			Slope(3, 4f, 4f, 12f, 8f);
			Slope(4, 12f, 4f, 4f, 8f);
			probe.slope(0);

			probe.type = (ushort)platformType;
			Expect(true, x * 16f + 8f, y * 16f + 8f, false, "platform treated solid");
			Expect(false, x * 16f + 8f, y * 16f + 8f, true, "platform filtered");
			probe.type = 380;
			Expect(true, x * 16f + 8f, y * 16f + 8f, false, "type 380 treated solid");
			Expect(false, x * 16f + 8f, y * 16f + 8f, true, "type 380 special filter");

			Expect(false, 0f, y * 16f, false, "left world margin");
			Expect(false, (Main.maxTilesX - 1) * 16f, y * 16f, false, "right world margin");
			Expect(false, float.NaN, y * 16f, false, "NaN coordinate");
			Expect(false, float.PositiveInfinity, y * 16f, false, "infinite coordinate");
		}
		finally
		{
			for (int dx = -1; dx <= 1; dx++) for (int dy = -1; dy <= 1; dy++)
				TileGridBridge.Assign(Main.tile, x + dx, y + dy, saved[dx + 1, dy + 1]);
		}
		long made = WorldPointSolidBridge.Calls - calls, missed = WorldPointSolidBridge.Mismatches - mismatches;
		if (made != expectedCalls || made == 0 || missed != 0)
			throw new InvalidOperationException("IsWorldPointSolid sweep calls=" + made + " expected=" + expectedCalls + " mismatches=" + missed);
		Console.WriteLine("[ORACLE] IsWorldPointSolid native-grid sweep: " + made + " block/platform/boundary cases, 0 mismatches, test area restored");
	}

	private static void WorldGenSolidTileSweep()
	{
		if (!TileGridBridge.On) return;
		int solidType = -1, solidTopType = -1, platformType = -1, noAttachType = -1;
		int ruleCount = Math.Min(Math.Min(Math.Min(Main.tileSolid.Length, Main.tileSolidTop.Length), Terraria.ID.TileID.Sets.Platforms.Length), Main.tileNoAttach.Length);
		for (int i = 0; i < ruleCount; i++)
		{
			if (solidType < 0 && Main.tileSolid[i] && !Main.tileSolidTop[i] && !Terraria.ID.TileID.Sets.Platforms[i] && !Main.tileNoAttach[i] && i != 10 && i != 380) solidType = i;
			if (solidTopType < 0 && Main.tileSolidTop[i] && !Terraria.ID.TileID.Sets.Platforms[i]) solidTopType = i;
			if (platformType < 0 && Main.tileSolid[i] && Terraria.ID.TileID.Sets.Platforms[i]) platformType = i;
			if (noAttachType < 0 && Main.tileSolid[i] && Main.tileNoAttach[i]) noAttachType = i;
		}
		if (solidType < 0 || solidTopType < 0 || platformType < 0 || noAttachType < 0 || !Main.tileSolid[10])
			throw new InvalidOperationException("WorldGen SolidTile sweep could not find reviewed rule types");

		int x = Math.Max(3, Math.Min(Main.maxTilesX - 4, _rectX + 18));
		int y = Math.Max(3, Math.Min(Main.maxTilesY - 4, _rectY + 18));
		Tile saved = Main.tile[x, y];
		long[] calls = new long[10], mismatches = new long[10];
		int[] expectedCalls = new int[10];
		for (int kind = 0; kind < 10; kind++)
		{
			calls[kind] = WorldGenSolidTileBridge.Calls(kind);
			mismatches[kind] = WorldGenSolidTileBridge.Mismatches(kind);
		}
		try
		{
			void Check(int kind, bool expected, bool actual, string name)
			{
				expectedCalls[kind]++;
				if (actual != expected) throw new InvalidOperationException("WorldGen SolidTile sweep " + name + " expected=" + expected + " actual=" + actual);
			}
			void AllAtCenter(bool expected, string name)
			{
				Check(0, expected, WorldGen.SolidTile(x, y), name + " SolidTile");
				Check(1, expected, WorldGen.SolidTile2(x, y), name + " SolidTile2");
				Check(2, expected, WorldGen.SolidTile3(x, y), name + " SolidTile3");
				Check(3, expected, WorldGen.SolidTileNoPlatforms(x, y), name + " NoPlatforms");
				Check(4, expected, WorldGen.SolidTileNoAttach(x, y), name + " NoAttach");
				Check(5, expected, WorldGen.SolidTileAllowBottomSlope(x, y), name + " AllowBottomSlope");
				Check(6, expected, WorldGen.SolidTileAllowPlatformTopFrame(x, y), name + " AllowPlatformTopFrame");
				Check(7, expected, WorldGen.SolidTileAllowTopSlope(x, y), name + " AllowTopSlope");
				Check(8, expected, WorldGen.SolidTileAllowLeftSlope(x, y), name + " AllowLeftSlope");
				Check(9, expected, WorldGen.SolidTileAllowRightSlope(x, y), name + " AllowRightSlope");
			}

			TileGridBridge.Assign(Main.tile, x, y, null);
			Check(0, true, WorldGen.SolidTile(x, y), "null SolidTile");
			Check(1, true, WorldGen.SolidTile2(x, y), "null SolidTile2");
			Check(2, false, WorldGen.SolidTile3(x, y), "null SolidTile3");
			Check(3, true, WorldGen.SolidTileNoPlatforms(x, y), "null NoPlatforms");
			Check(4, true, WorldGen.SolidTileNoAttach(x, y), "null NoAttach");
			Check(5, true, WorldGen.SolidTileAllowBottomSlope(x, y), "null AllowBottomSlope");
			Check(6, true, WorldGen.SolidTileAllowPlatformTopFrame(x, y), "null AllowPlatformTopFrame");
			Check(7, true, WorldGen.SolidTileAllowTopSlope(x, y), "null AllowTopSlope");
			Check(8, true, WorldGen.SolidTileAllowLeftSlope(x, y), "null AllowLeftSlope");
			Check(9, true, WorldGen.SolidTileAllowRightSlope(x, y), "null AllowRightSlope");

			Tile probe = new Tile();
			TileGridBridge.Assign(Main.tile, x, y, probe);
			probe.type = (ushort)solidType; probe.active(active: true);
			AllAtCenter(true, "ordinary full block");
			Check(0, true, WorldGen.SolidTile(new Microsoft.Xna.Framework.Point(x, y)), "Point SolidTile adapter");
			Check(1, true, WorldGen.SolidTile2(new Microsoft.Xna.Framework.Point(x, y)), "Point SolidTile2 adapter");
			Check(2, true, WorldGen.SolidTile3(new Microsoft.Xna.Framework.Point(x, y)), "Point SolidTile3 adapter");
			Check(3, true, WorldGen.SolidTileNoPlatforms(new Microsoft.Xna.Framework.Point(x, y)), "Point NoPlatforms adapter");

			probe.inActive(inActive: true);
			AllAtCenter(false, "actuated block");
			probe.inActive(inActive: false);
			probe.type = 10;
			Check(0, true, WorldGen.SolidTile(x, y, noDoors: false), "door allowed");
			Check(0, false, WorldGen.SolidTile(x, y, noDoors: true), "door excluded");

			probe.type = (ushort)solidType; probe.halfBrick(halfBrick: true);
			Check(0, false, WorldGen.SolidTile(x, y), "half SolidTile");
			Check(1, false, WorldGen.SolidTile2(x, y), "half SolidTile2");
			Check(2, true, WorldGen.SolidTile3(x, y), "half SolidTile3");
			Check(4, false, WorldGen.SolidTileNoAttach(x, y), "half NoAttach");
			Check(5, false, WorldGen.SolidTileAllowBottomSlope(x, y), "half AllowBottomSlope");
			Check(6, true, WorldGen.SolidTileAllowPlatformTopFrame(x, y), "half AllowPlatformTopFrame");
			Check(7, true, WorldGen.SolidTileAllowTopSlope(x, y), "half AllowTopSlope");
			Check(8, false, WorldGen.SolidTileAllowLeftSlope(x, y), "half AllowLeftSlope");
			Check(9, false, WorldGen.SolidTileAllowRightSlope(x, y), "half AllowRightSlope");
			probe.halfBrick(halfBrick: false);

			void Slope(byte slope, bool bottom, bool top, bool left, bool right)
			{
				probe.slope(slope);
				Check(0, false, WorldGen.SolidTile(x, y), "slope " + slope + " SolidTile");
				Check(1, false, WorldGen.SolidTile2(x, y), "slope " + slope + " SolidTile2");
				Check(2, true, WorldGen.SolidTile3(x, y), "slope " + slope + " SolidTile3");
				Check(5, bottom, WorldGen.SolidTileAllowBottomSlope(x, y), "slope " + slope + " AllowBottom");
				Check(7, top, WorldGen.SolidTileAllowTopSlope(x, y), "slope " + slope + " AllowTop");
				Check(8, left, WorldGen.SolidTileAllowLeftSlope(x, y), "slope " + slope + " AllowLeft");
				Check(9, right, WorldGen.SolidTileAllowRightSlope(x, y), "slope " + slope + " AllowRight");
			}
			Slope(1, false, true, false, true);
			Slope(2, false, true, true, false);
			Slope(3, true, false, false, true);
			Slope(4, true, false, true, false);
			probe.slope(0);

			probe.type = (ushort)platformType; probe.slope(1);
			int platformWidth = Terraria.ObjectData.TileObjectData.PlatformFrameWidth();
			probe.frameX = (short)(12 * platformWidth);
			Check(3, false, WorldGen.SolidTileNoPlatforms(x, y), "platform excluded");
			Check(5, true, WorldGen.SolidTileAllowBottomSlope(x, y), "proper platform top slope");
			Check(6, true, WorldGen.SolidTileAllowPlatformTopFrame(x, y), "proper platform frame");
			Check(7, false, WorldGen.SolidTileAllowTopSlope(x, y), "platform slope without half");
			Check(8, false, WorldGen.SolidTileAllowLeftSlope(x, y), "platform left rejected");
			Check(9, false, WorldGen.SolidTileAllowRightSlope(x, y), "platform right rejected");
			probe.frameX = (short)(8 * platformWidth);
			Check(5, false, WorldGen.SolidTileAllowBottomSlope(x, y), "improper platform top slope");
			Check(6, false, WorldGen.SolidTileAllowPlatformTopFrame(x, y), "improper platform frame");
			probe.slope(0); probe.halfBrick(halfBrick: true);
			Check(7, true, WorldGen.SolidTileAllowTopSlope(x, y), "platform half top");
			probe.halfBrick(halfBrick: false);

			probe.type = (ushort)solidTopType;
			Check(0, false, WorldGen.SolidTile(x, y), "solid-top SolidTile");
			Check(2, false, WorldGen.SolidTile3(x, y), "solid-top SolidTile3");
			Check(3, true, WorldGen.SolidTileNoPlatforms(x, y), "solid-top NoPlatforms");
			Check(5, true, WorldGen.SolidTileAllowBottomSlope(x, y), "solid-top AllowBottom");
			Check(6, true, WorldGen.SolidTileAllowPlatformTopFrame(x, y), "solid-top AllowPlatform");

			probe.type = (ushort)noAttachType;
			Check(4, false, WorldGen.SolidTileNoAttach(x, y), "no-attach type");
			probe.type = 380;
			Check(7, true, WorldGen.SolidTileAllowTopSlope(x, y), "type 380 special solid");

			Check(0, false, WorldGen.SolidTile(-1, y), "outside SolidTile");
			Check(1, false, WorldGen.SolidTile2(-1, y), "outside SolidTile2");
			Check(2, false, WorldGen.SolidTile3(0, y), "margin SolidTile3");
			Check(3, true, WorldGen.SolidTileNoPlatforms(-1, y), "outside NoPlatforms");
			Check(4, false, WorldGen.SolidTileNoAttach(-1, y), "outside NoAttach");
			Check(5, true, WorldGen.SolidTileAllowBottomSlope(-1, y), "outside AllowBottom");
			Check(6, true, WorldGen.SolidTileAllowPlatformTopFrame(-1, y), "outside AllowPlatform");
			Check(7, false, WorldGen.SolidTileAllowTopSlope(-1, y), "outside AllowTop");
			Check(8, false, WorldGen.SolidTileAllowLeftSlope(-1, y), "outside AllowLeft");
			Check(9, false, WorldGen.SolidTileAllowRightSlope(-1, y), "outside AllowRight");
		}
		finally
		{
			TileGridBridge.Assign(Main.tile, x, y, saved);
		}

		int total = 0;
		for (int kind = 0; kind < 10; kind++)
		{
			long made = WorldGenSolidTileBridge.Calls(kind) - calls[kind];
			long missed = WorldGenSolidTileBridge.Mismatches(kind) - mismatches[kind];
			if (made != expectedCalls[kind] || made == 0 || missed != 0)
				throw new InvalidOperationException("WorldGen SolidTile sweep kind=" + kind + " calls=" + made + " expected=" + expectedCalls[kind] + " mismatches=" + missed);
			total += expectedCalls[kind];
		}
		Console.WriteLine("[ORACLE] WorldGen SolidTile native-grid sweep: " + total + " calls across 10 predicates, 0 mismatches, test tile restored");
	}

	private static void CanHitSweep()
	{
		if (!TileGridBridge.On) return;
		int solidType = -1, solidTopType = -1;
		for (int i = 0; i < Math.Min(Main.tileSolid.Length, Main.tileSolidTop.Length); i++)
		{
			if (solidType < 0 && Main.tileSolid[i] && !Main.tileSolidTop[i]) solidType = i;
			if (solidTopType < 0 && Main.tileSolidTop[i]) solidTopType = i;
		}
		if (solidType < 0 || solidTopType < 0) throw new InvalidOperationException("CanHit sweep could not find solid rule types");

		int left = Math.Max(3, Math.Min(Main.maxTilesX - 13, _rectX + 30));
		int top = Math.Max(3, Math.Min(Main.maxTilesY - 48, _rectY + 30));
		const int width = 10, height = 7;
		Tile[,] saved = new Tile[width, height];
		long hitCalls = CanHitBridge.CanHitCalls, hitMisses = CanHitBridge.CanHitMismatches;
		long lineCalls = CanHitBridge.CanHitLineCalls, lineMisses = CanHitBridge.CanHitLineMismatches;
		long checkCalls = CanHitBridge.CanHitCheckCalls, checkMisses = CanHitBridge.CanHitCheckMismatches;
		int expectedHit = 0, expectedLine = 0, expectedCheck = 0;
		try
		{
			for (int dx = 0; dx < width; dx++) for (int dy = 0; dy < height; dy++)
			{
				saved[dx, dy] = Main.tile[left + dx, top + dy];
				TileGridBridge.Assign(Main.tile, left + dx, top + dy, new Tile());
			}
			Microsoft.Xna.Framework.Point p1 = new Microsoft.Xna.Framework.Point((left + 1) * 16, (top + 3) * 16);
			Microsoft.Xna.Framework.Point p2 = new Microsoft.Xna.Framework.Point((left + 8) * 16, (top + 3) * 16);
			Microsoft.Xna.Framework.Vector2 v1 = new Microsoft.Xna.Framework.Vector2(p1.X, p1.Y);
			Microsoft.Xna.Framework.Vector2 v2 = new Microsoft.Xna.Framework.Vector2(p2.X, p2.Y);
			void Hit(bool expected, string name)
			{
				expectedHit++;
				bool actual = Collision.CanHit(p1, 0, 0, p2, 0, 0);
				if (actual != expected) throw new InvalidOperationException("CanHit sweep " + name + " expected=" + expected + " actual=" + actual);
			}
			void Line(bool expected, string name)
			{
				expectedLine++;
				bool actual = Collision.CanHitLine(v1, 0, 0, v2, 0, 0);
				if (actual != expected) throw new InvalidOperationException("CanHitLine sweep " + name + " expected=" + expected + " actual=" + actual);
			}
			void Center(ushort type, ushort header)
			{
				Tile tile = new Tile(); tile.type = type; tile.sTileHeader = header;
				TileGridBridge.Assign(Main.tile, left + 5, top + 3, tile);
			}

			Hit(true, "clear horizontal"); Line(true, "clear horizontal");
			p2 = new Microsoft.Xna.Framework.Point((left + 1) * 16, (top + 5) * 16); v2 = new Microsoft.Xna.Framework.Vector2(p2.X, p2.Y);
			Hit(true, "clear vertical"); Line(true, "clear vertical");
			p2 = new Microsoft.Xna.Framework.Point((left + 8) * 16, (top + 3) * 16); v2 = new Microsoft.Xna.Framework.Vector2(p2.X, p2.Y);

			Center((ushort)solidType, 0x20); Hit(false, "full center"); Line(false, "full center");
			Center((ushort)solidType, 0x60); Hit(true, "actuated center"); Line(true, "actuated center");
			Center((ushort)solidTopType, 0x20); Hit(true, "solid-top center"); Line(true, "solid-top center");
			Center((ushort)solidType, 0x420); Hit(false, "half-brick center"); Line(false, "half-brick center");
			Center((ushort)solidType, 0x1020); Hit(false, "slope center"); Line(false, "slope center");
			Center(0, 0);

			Tile upper = new Tile(); upper.type = (ushort)solidType; upper.active(active: true);
			Tile lower = new Tile(); lower.type = (ushort)solidType; lower.active(active: true);
			TileGridBridge.Assign(Main.tile, left + 5, top + 2, upper);
			TileGridBridge.Assign(Main.tile, left + 5, top + 4, lower);
			Hit(false, "paired side blocks"); Line(false, "three-wide side block");
			upper.halfBrick(halfBrick: true);
			Hit(true, "half side opens CanHit pair"); Line(false, "half side still blocks CanHitLine");
			TileGridBridge.Assign(Main.tile, left + 5, top + 2, new Tile());
			TileGridBridge.Assign(Main.tile, left + 5, top + 4, new Tile());

			TileGridBridge.Assign(Main.tile, left + 5, top + 3, null);
			Hit(false, "null center"); Line(false, "null center");
			TileGridBridge.Assign(Main.tile, left + 5, top + 3, new Tile());
			expectedHit++;
			if (!Collision.CanHit(v1, 0, 0, v2, 0, 0)) throw new InvalidOperationException("CanHit Vector2 adapter failed");

			expectedCheck++;
			if (!Collision.CanHitWithCheck(v1, 0, 0, v2, 0, 0, (x, y) => true)) throw new InvalidOperationException("CanHitWithCheck all-true callback failed");
			expectedCheck++;
			if (Collision.CanHitWithCheck(v1, 0, 0, v2, 0, 0, (x, y) => x != left + 5)) throw new InvalidOperationException("CanHitWithCheck false callback failed");
			expectedCheck++;
			if (Collision.CanHitWithCheck(v1, 0, 0, v2, 0, 0, (x, y) => { if (x == left + 5) throw new InvalidOperationException("expected callback throw"); return true; })) throw new InvalidOperationException("CanHitWithCheck thrown callback failed");
			Center((ushort)solidType, 0x20);
			expectedCheck++;
			if (Collision.CanHitWithCheck(v1, 0, 0, v2, 0, 0, (x, y) => true)) throw new InvalidOperationException("CanHitWithCheck solid blocker failed");
		}
		finally
		{
			for (int dx = 0; dx < width; dx++) for (int dy = 0; dy < height; dy++)
				TileGridBridge.Assign(Main.tile, left + dx, top + dy, saved[dx, dy]);
		}
		long madeHit = CanHitBridge.CanHitCalls - hitCalls, missedHit = CanHitBridge.CanHitMismatches - hitMisses;
		long madeLine = CanHitBridge.CanHitLineCalls - lineCalls, missedLine = CanHitBridge.CanHitLineMismatches - lineMisses;
		long madeCheck = CanHitBridge.CanHitCheckCalls - checkCalls, missedCheck = CanHitBridge.CanHitCheckMismatches - checkMisses;
		if (madeHit != expectedHit || madeHit == 0 || missedHit != 0 || madeLine != expectedLine || madeLine == 0 || missedLine != 0 || madeCheck != expectedCheck || missedCheck != 0)
			throw new InvalidOperationException("CanHit sweep calls=" + madeHit + "/" + madeLine + "/" + madeCheck + " expected=" + expectedHit + "/" + expectedLine + "/" + expectedCheck + " mismatches=" + missedHit + "/" + missedLine + "/" + missedCheck);
		Console.WriteLine("[ORACLE] CanHit native-grid sweep: CanHit=" + madeHit + " CanHitLine=" + madeLine + " CanHitWithCheck=" + madeCheck + ", 0 mismatches, test corridor restored");
	}

	private static void LineSightSweep()
	{
		if (!TileGridBridge.On) return;
		int solidType = -1, houseWall = -1, ordinaryWall = -1;
		for (int i = 0; i < Main.tileSolid.Length; i++) if (solidType < 0 && Main.tileSolid[i] && !Main.tileSolidTop[i]) solidType = i;
		for (int i = 1; i < Main.wallHouse.Length; i++)
		{
			if (houseWall < 0 && Main.wallHouse[i]) houseWall = i;
			if (ordinaryWall < 0 && !Main.wallHouse[i]) ordinaryWall = i;
		}
		if (solidType < 0 || houseWall < 0 || ordinaryWall < 0) throw new InvalidOperationException("line-sight sweep could not find tile/wall rules");
		int left = Math.Max(3, Math.Min(Main.maxTilesX - 15, _rectX + 44));
		int top = Math.Max(3, Math.Min(Main.maxTilesY - 50, _rectY + 44));
		const int width = 12, height = 9;
		Tile[,] saved = new Tile[width, height];
		long hc = LineSightBridge.HitLineCalls, hm = LineSightBridge.HitLineMismatches;
		long ac = LineSightBridge.SpecificWallCalls, am = LineSightBridge.SpecificWallMismatches;
		long wc = LineSightBridge.WallLineCalls, wm = LineSightBridge.WallLineMismatches;
		long sc = LineSightBridge.WallSubstepCalls, sm = LineSightBridge.WallSubstepMismatches;
		long pc = LineSightBridge.SpecificSubstepCalls, pm = LineSightBridge.SpecificSubstepMismatches;
		int expectedHit = 0, expectedAny = 0, expectedWall = 0, expectedSubstep = 0, expectedSpecific = 0;
		try
		{
			for (int dx = 0; dx < width; dx++) for (int dy = 0; dy < height; dy++)
			{
				saved[dx, dy] = Main.tile[left + dx, top + dy];
				TileGridBridge.Assign(Main.tile, left + dx, top + dy, new Tile());
			}
			int x1 = left + 1, y = top + 4, x2 = left + 10;
			void Hit(bool result, Point point, int ix, int iy, List<Point> ignored, string name)
			{
				expectedHit++;
				bool actual = Collision.HitLine(x1, y, x2, y, ix, iy, ignored, out Point col);
				if (actual != result || col != point) throw new InvalidOperationException("HitLine sweep " + name + " expected=" + result + "/" + point + " actual=" + actual + "/" + col);
			}
			void Any(bool result, ushort wall, string name)
			{
				expectedAny++;
				bool actual = Collision.AnyWallOfTypeOnLine(x1, y, x2, y, wall);
				if (actual != result) throw new InvalidOperationException("AnyWall sweep " + name + " expected=" + result + " actual=" + actual);
			}
			void Wall(Point point, string name)
			{
				expectedWall++;
				Point actual = Collision.HitLineWall(x1, y, x2, y);
				if (actual != point) throw new InvalidOperationException("HitLineWall sweep " + name + " expected=" + point + " actual=" + actual);
			}
			void Substep(int x, int yy, bool result, string name)
			{
				expectedSubstep++;
				bool actual = Collision.HitWallSubstep(x, yy);
				if (actual != result) throw new InvalidOperationException("HitWallSubstep sweep " + name + " expected=" + result + " actual=" + actual);
			}
			void Specific(int x, int yy, ushort wall, bool result, string name)
			{
				expectedSpecific++;
				bool actual = Collision.HitSpecificWallSubstep(x, yy, wall);
				if (actual != result) throw new InvalidOperationException("HitSpecificWallSubstep sweep " + name + " expected=" + result + " actual=" + actual);
			}

			Hit(true, new Point(x2, y), 0, 0, new List<Point>(), "clear");
			Tile center = Main.tile[left + 6, y]; center.type = (ushort)solidType; center.active(active: true);
			Hit(true, new Point(left + 6, y), 0, 0, new List<Point>(), "center blocker");
			Hit(true, new Point(x2, y), 0, 0, new List<Point> { new Point(left + 6, y) }, "ignored blocker");
			center.inActive(inActive: true);
			Hit(true, new Point(x2, y), 0, 0, new List<Point>(), "actuated blocker");
			center.inActive(inActive: false); center.active(active: false);
			TileGridBridge.Assign(Main.tile, left + 6, y - 1, null);
			Hit(false, new Point(left + 6, y - 1), 0, 0, new List<Point>(), "null side");
			TileGridBridge.Assign(Main.tile, left + 6, y - 1, new Tile());

			Main.tile[left + 6, y].wall = (ushort)ordinaryWall;
			Specific(left + 6, y, (ushort)ordinaryWall, true, "matching wall");
			Specific(left + 6, y, (ushort)houseWall, false, "different wall");
			Substep(left + 6, y, true, "exposed ordinary wall");
			Any(true, (ushort)ordinaryWall, "matching wall");
			Any(false, (ushort)houseWall, "different wall");
			expectedAny++;
			if (Collision.AnyWallOfTypeOnLine(x1, y, x1, y, (ushort)ordinaryWall)) throw new InvalidOperationException("AnyWall same-point must be false");
			Wall(new Point(left + 6, y), "exposed ordinary wall");
			Main.tile[left + 6, y].wall = 0;
			Substep(left + 6, y, false, "no wall");
			Wall(new Point(x2, y), "no wall");
			Main.tile[left + 6, y].wall = (ushort)houseWall;
			Substep(left + 6, y, true, "house wall");
			Wall(new Point(left + 6, y), "house wall");
			for (int dx = -1; dx <= 1; dx++) for (int dy = -1; dy <= 1; dy++)
			{
				Tile tile = Main.tile[left + 6 + dx, y + dy];
				tile.wall = (ushort)houseWall;
				tile.type = (ushort)solidType;
				tile.active(active: true);
			}
			Substep(left + 6, y, false, "fully enclosed wall");
		}
		finally
		{
			for (int dx = 0; dx < width; dx++) for (int dy = 0; dy < height; dy++)
				TileGridBridge.Assign(Main.tile, left + dx, top + dy, saved[dx, dy]);
		}
		long madeHit = LineSightBridge.HitLineCalls - hc, missedHit = LineSightBridge.HitLineMismatches - hm;
		long madeAny = LineSightBridge.SpecificWallCalls - ac, missedAny = LineSightBridge.SpecificWallMismatches - am;
		long madeWall = LineSightBridge.WallLineCalls - wc, missedWall = LineSightBridge.WallLineMismatches - wm;
		long madeSubstep = LineSightBridge.WallSubstepCalls - sc, missedSubstep = LineSightBridge.WallSubstepMismatches - sm;
		long madeSpecific = LineSightBridge.SpecificSubstepCalls - pc, missedSpecific = LineSightBridge.SpecificSubstepMismatches - pm;
		if (madeHit != expectedHit || missedHit != 0 || madeAny != expectedAny || missedAny != 0 || madeWall != expectedWall || missedWall != 0
			|| madeSubstep != expectedSubstep || madeSubstep == 0 || missedSubstep != 0 || madeSpecific != expectedSpecific || madeSpecific == 0 || missedSpecific != 0)
			throw new InvalidOperationException("line-sight sweep calls=" + madeHit + "/" + madeAny + "/" + madeWall + "/" + madeSubstep + "/" + madeSpecific
				+ " expected=" + expectedHit + "/" + expectedAny + "/" + expectedWall + "/" + expectedSubstep + "/" + expectedSpecific
				+ " mismatches=" + missedHit + "/" + missedAny + "/" + missedWall + "/" + missedSubstep + "/" + missedSpecific);
		Console.WriteLine("[ORACLE] line-sight native-grid sweep: HitLine=" + madeHit + " AnyWall=" + madeAny + " HitLineWall=" + madeWall
			+ " HitWallSubstep=" + madeSubstep + " HitSpecificWallSubstep=" + madeSpecific + ", 0 mismatches, corridor restored");
	}

	private static void LiquidContactSweep()
	{
		if (!TileGridBridge.On) return;
		int solidType = -1;
		for (int i = 0; i < Main.tileSolid.Length; i++) if (Main.tileSolid[i] && !Main.tileSolidTop[i]) { solidType = i; break; }
		if (solidType < 0) throw new InvalidOperationException("liquid-contact sweep could not find an ordinary solid tile type");
		int left = Math.Max(12, Math.Min(Main.maxTilesX - 22, _rectX + 60));
		int top = Math.Max(12, Math.Min(Main.maxTilesY - 52, _rectY + 60));
		const int width = 8, height = 8;
		Tile[,] saved = new Tile[width, height];
		bool savedHoney = Collision.honey, savedShimmer = Collision.shimmer;
		long wetCalls = LiquidContactBridge.WetCalls, wetMisses = LiquidContactBridge.WetMismatches;
		long lavaCalls = LiquidContactBridge.LavaCalls, lavaMisses = LiquidContactBridge.LavaMismatches;
		long drownCalls = LiquidContactBridge.DrownCalls, drownMisses = LiquidContactBridge.DrownMismatches;
		long lineCalls = LiquidContactBridge.WaterLineCalls, lineMisses = LiquidContactBridge.WaterLineMismatches;
		long iterateCalls = LiquidContactBridge.IterateCalls, iterateMisses = LiquidContactBridge.IterateMismatches;
		int expectedWet = 0, expectedLava = 0, expectedDrown = 0, expectedLine = 0, expectedIterate = 0;
		try
		{
			for (int dx = 0; dx < width; dx++) for (int dy = 0; dy < height; dy++)
			{
				saved[dx, dy] = Main.tile[left + dx, top + dy];
				TileGridBridge.Assign(Main.tile, left + dx, top + dy, new Tile());
			}
			int x = left + 3, y = top + 3;
			Vector2 position = new Vector2(x * 16, y * 16);
			void Clear()
			{
				for (int dx = 1; dx < width - 1; dx++) for (int dy = 1; dy < height - 1; dy++)
					TileGridBridge.Assign(Main.tile, left + dx, top + dy, new Tile());
			}
			void Liquid(int xx, int yy, byte amount, int kind)
			{
				Tile tile = Main.tile[xx, yy]; tile.liquid = amount; tile.liquidType(kind);
			}
			void Wet(bool result, bool honey, bool shimmer, string name)
			{
				expectedWet++;
				bool actual = Collision.WetCollision(position, 16, 16);
				if (actual != result || Collision.honey != honey || Collision.shimmer != shimmer)
					throw new InvalidOperationException("WetCollision sweep " + name + " expected=" + result + "/" + honey + "/" + shimmer + " actual=" + actual + "/" + Collision.honey + "/" + Collision.shimmer);
			}
			void Lava(bool result, string name)
			{
				expectedLava++;
				bool actual = Collision.LavaCollision(position, 16, 16);
				if (actual != result) throw new InvalidOperationException("LavaCollision sweep " + name + " expected=" + result + " actual=" + actual);
			}
			void Drown(Vector2 at, bool includeSlopes, bool result, string name)
			{
				expectedDrown++;
				bool actual = Collision.DrownCollision(at, 16, 16, 1f, includeSlopes);
				if (actual != result) throw new InvalidOperationException("DrownCollision sweep " + name + " expected=" + result + " actual=" + actual);
			}

			Wet(false, false, false, "empty"); Lava(false, "empty");
			foreach (int kind in new[] { 0, 1, 2, 3 })
			{
				Clear(); Liquid(x, y, 255, kind);
				Wet(true, kind == 2, kind == 3, "kind " + kind);
				if (kind == 0 || kind == 1) Lava(kind == 1, "kind " + kind);
				Drown(position + new Vector2(0f, 2f), false, kind == 0 || kind == 2, "kind " + kind);
			}

			Clear(); Liquid(x, y, 255, 0);
			Tile slope = Main.tile[x, y]; slope.type = (ushort)solidType; slope.active(active: true); slope.slope(1);
			Vector2 below = new Vector2(x * 16, (y + 1) * 16);
			Drown(below, false, false, "solid slope excluded");
			Drown(below, true, true, "solid slope included");

			Clear(); Liquid(x, y - 1, 32, 0);
			expectedLine++;
			if (!Collision.GetWaterLine(x, y, out float waterLine) || waterLine != y * 16 - 2) throw new InvalidOperationException("GetWaterLine upper-cell height failed: " + waterLine);
			Liquid(x, y - 2, 1, 0);
			expectedLine++;
			if (Collision.GetWaterLine(x, y, out waterLine) || waterLine != 0f) throw new InvalidOperationException("GetWaterLine cover rejection failed: " + waterLine);

			Clear();
			for (int yy = y; yy <= y + 2; yy++) Liquid(x, yy, 255, 0);
			expectedIterate++;
			if (!Collision.GetWaterLineIterate(x, y + 2, out waterLine) || waterLine != y * 16) throw new InvalidOperationException("GetWaterLineIterate scan failed: " + waterLine);

			Clear();
			for (int yy = y - 2; yy <= y + 1; yy++) TileGridBridge.Assign(Main.tile, x, yy, null);
			expectedLine++;
			if (Collision.GetWaterLine(x, y, out waterLine) || waterLine != 0f) throw new InvalidOperationException("GetWaterLine null initialization failed: " + waterLine);
		}
		finally
		{
			for (int dx = 0; dx < width; dx++) for (int dy = 0; dy < height; dy++) TileGridBridge.Assign(Main.tile, left + dx, top + dy, saved[dx, dy]);
			Collision.honey = savedHoney; Collision.shimmer = savedShimmer;
		}
		long madeWet = LiquidContactBridge.WetCalls - wetCalls, missedWet = LiquidContactBridge.WetMismatches - wetMisses;
		long madeLava = LiquidContactBridge.LavaCalls - lavaCalls, missedLava = LiquidContactBridge.LavaMismatches - lavaMisses;
		long madeDrown = LiquidContactBridge.DrownCalls - drownCalls, missedDrown = LiquidContactBridge.DrownMismatches - drownMisses;
		long madeLine = LiquidContactBridge.WaterLineCalls - lineCalls, missedLine = LiquidContactBridge.WaterLineMismatches - lineMisses;
		long madeIterate = LiquidContactBridge.IterateCalls - iterateCalls, missedIterate = LiquidContactBridge.IterateMismatches - iterateMisses;
		if (madeWet != expectedWet || madeWet == 0 || missedWet != 0 || madeLava != expectedLava || madeLava == 0 || missedLava != 0
			|| madeDrown != expectedDrown || madeDrown == 0 || missedDrown != 0 || madeLine != expectedLine || madeLine == 0 || missedLine != 0
			|| madeIterate != expectedIterate || madeIterate == 0 || missedIterate != 0)
			throw new InvalidOperationException("liquid-contact sweep calls=" + madeWet + "/" + madeLava + "/" + madeDrown + "/" + madeLine + "/" + madeIterate
				+ " expected=" + expectedWet + "/" + expectedLava + "/" + expectedDrown + "/" + expectedLine + "/" + expectedIterate
				+ " mismatches=" + missedWet + "/" + missedLava + "/" + missedDrown + "/" + missedLine + "/" + missedIterate);
		Console.WriteLine("[ORACLE] liquid-contact sweep: Wet=" + madeWet + " Lava=" + madeLava + " Drown=" + madeDrown + " WaterLine=" + madeLine + " Iterate=" + madeIterate + ", 0 mismatches, arena restored");
	}

	private static void WaterCollisionSweep()
	{
		if (!TileGridBridge.On) return;
		int left = Math.Max(12, Math.Min(Main.maxTilesX - 20, _rectX + 72));
		int top = Math.Max(12, Math.Min(Main.maxTilesY - 50, _rectY + 72));
		const int width = 6, height = 6;
		Tile[,] saved = new Tile[width, height];
		long calls = WaterCollisionBridge.Calls, misses = WaterCollisionBridge.Mismatches;
		int expected = 0;
		try
		{
			for (int dx = 0; dx < width; dx++) for (int dy = 0; dy < height; dy++)
			{
				saved[dx, dy] = Main.tile[left + dx, top + dy];
				TileGridBridge.Assign(Main.tile, left + dx, top + dy, new Tile());
			}
			int x = left + 2, y = top + 3;
			Vector2 position = new Vector2(x * 16, y * 16 - 20);
			Vector2 velocity = new Vector2(0f, 10f);
			void Clear()
			{
				for (int dx = 1; dx < width - 1; dx++) for (int dy = 1; dy < height - 1; dy++)
					TileGridBridge.Assign(Main.tile, left + dx, top + dy, new Tile());
			}
			void Liquid(int yy, byte amount, int kind)
			{
				Tile tile = Main.tile[x, yy]; tile.liquid = amount; tile.liquidType(kind);
			}
			void Check(Vector2 at, Vector2 speed, bool fallThrough, bool fall2, bool lavaWalk, Vector2 result, string name)
			{
				expected++;
				Vector2 actual = Collision.WaterCollision(at, speed, 16, 16, fallThrough, fall2, lavaWalk);
				if (actual != result) throw new InvalidOperationException("WaterCollision sweep " + name + " expected=" + result + " actual=" + actual);
			}

			Check(position, velocity, false, false, true, velocity, "empty");
			foreach (int kind in new[] { 0, 2, 3 })
			{
				Clear(); Liquid(y, 255, kind);
				Check(position, velocity, false, false, true, new Vector2(0f, 4f), "walk kind " + kind);
			}
			Clear(); Liquid(y, 255, 0);
			Check(position, velocity, true, false, true, velocity, "fall through");
			Check(position, velocity, false, true, true, new Vector2(0f, 4f), "fall2 ignored");
			Clear(); Liquid(y, 255, 1);
			Check(position, velocity, false, false, false, velocity, "lava walk disabled");
			Check(position, velocity, false, false, true, new Vector2(0f, 4f), "lava walk enabled");
			Liquid(y - 1, 1, 0);
			Check(position, velocity, false, false, true, new Vector2(0f, 2f), "upper liquid surface wins");
			Clear(); Liquid(y, 31, 0);
			Vector2 shallowPosition = new Vector2(x * 16, y * 16 - 2);
			Check(shallowPosition, new Vector2(0f, 2f), false, false, true, Vector2.Zero, "shallow integer surface");
			Check(new Vector2((x + 1) * 16, position.Y), velocity, false, false, true, velocity, "strict horizontal edge");
		}
		finally
		{
			for (int dx = 0; dx < width; dx++) for (int dy = 0; dy < height; dy++) TileGridBridge.Assign(Main.tile, left + dx, top + dy, saved[dx, dy]);
		}
		long made = WaterCollisionBridge.Calls - calls, mismatches = WaterCollisionBridge.Mismatches - misses;
		if (made != expected || made == 0 || mismatches != 0)
			throw new InvalidOperationException("WaterCollision sweep calls=" + made + " expected=" + expected + " mismatches=" + mismatches);
		Console.WriteLine("[ORACLE] WaterCollision sweep: calls=" + made + ", 0 mismatches, arena restored");
	}

	private static void MovementCollisionSweep()
	{
		if (!TileGridBridge.On) return;
		int left=Math.Max(12,Math.Min(Main.maxTilesX-20,_rectX+84));
		int top=Math.Max(12,Math.Min(Main.maxTilesY-50,_rectY+84));
		Tile[,] saved=new Tile[5,5];
		long nc=MovementCollisionBridge.NoSlopeCalls,nm=MovementCollisionBridge.NoSlopeMismatches;
		try
		{
			for(int dx=0;dx<5;dx++)for(int dy=0;dy<5;dy++){saved[dx,dy]=Main.tile[left+dx,top+dy];TileGridBridge.Assign(Main.tile,left+dx,top+dy,new Tile());}
			int solid=-1;for(int i=0;i<Main.tileSolid.Length;i++)if(Main.tileSolid[i]&&!Main.tileSolidTop[i]){solid=i;break;}
			if(solid<0)throw new InvalidOperationException("movement sweep has no ordinary solid tile type");
			Tile floor=Main.tile[left+2,top+2];floor.type=(ushort)solid;floor.active(true);
			Vector2 at=new Vector2((left+2)*16,(top+2)*16-32);
			Vector2 got=Collision.noSlopeCollision(at,new Vector2(0f,20f),16,16);
			if(got!=new Vector2(0f,16f)||!Collision.down)throw new InvalidOperationException("noSlopeCollision floor result="+got+" down="+Collision.down);
			got=Collision.noSlopeCollision(new Vector2((left+2)*16,(top+2)*16+17),new Vector2(0f,-10f),16,16);
			if(got!=new Vector2(0f,-0.99f)||!Collision.up)throw new InvalidOperationException("noSlopeCollision ceiling result="+got+" up="+Collision.up);
			ProjectileBridge.MovementCoreLaboratory(-1,left+2,top+2);
		}
		finally{for(int dx=0;dx<5;dx++)for(int dy=0;dy<5;dy++)TileGridBridge.Assign(Main.tile,left+dx,top+dy,saved[dx,dy]);}
		long calls=MovementCollisionBridge.NoSlopeCalls-nc,misses=MovementCollisionBridge.NoSlopeMismatches-nm;
		if(calls!=2||misses!=0)throw new InvalidOperationException("movement sweep noSlope calls="+calls+" mismatches="+misses);
		Console.WriteLine("[ORACLE] movement-collision sweep: noSlope=2, 0 mismatches, arena restored");
	}

	private static void CollisionSearchSweep()
	{
		if (!TileGridBridge.On) return;
		int left = Math.Max(12, Math.Min(Main.maxTilesX - 24, _rectX + 96));
		int top = Math.Max(12, Math.Min(Main.maxTilesY - 52, _rectY + 96));
		const int span = 11;
		Tile[,] saved = new Tile[span, span];
		bool savedUp = Collision.up, savedDown = Collision.down, savedStair = Collision.stair;
		bool savedStairFall = Collision.stairFall, savedSloping = Collision.sloping;
		long[] calls = new long[6], misses = new long[6];
		for (int i = 0; i < 6; i++) { calls[i] = CollisionSearchBridge.CallCount(i); misses[i] = CollisionSearchBridge.MismatchCount(i); }
		int solid = -1;
		for (int i = 0; i < Main.tileSolid.Length; i++) if (Main.tileSolid[i] && !Main.tileSolidTop[i]) { solid = i; break; }
		if (solid < 0) throw new InvalidOperationException("collision-search sweep has no ordinary solid tile type");
		try
		{
			for (int dx = 0; dx < span; dx++) for (int dy = 0; dy < span; dy++)
			{
				saved[dx, dy] = Main.tile[left + dx, top + dy];
				TileGridBridge.Assign(Main.tile, left + dx, top + dy, new Tile());
			}
			int x = left + 5, y = top + 5;
			Tile block = Main.tile[x, y]; block.type = (ushort)solid; block.active(true);
			float tx = x * 16f, ty = y * 16f;
			bool[] sides = new bool[6];
			var contacts = new List<Collision.TileContact>();
			Vector2[] positions =
			{
				new Vector2(tx + 16f, ty), new Vector2(tx - 16f, ty),
				new Vector2(tx, ty + 16f), new Vector2(tx, ty - 16f),
				new Vector2(tx + 16f, ty - 16f), new Vector2(tx - 16f, ty - 16f)
			};
			foreach (Vector2 p in positions)
			{
				Collision.BuildTileContacts(p, 16, 16, contacts);
				foreach (Collision.TileContact contact in contacts) sides[(int)contact.Side] = true;
			}
			for (int i = 0; i < sides.Length; i++) if (!sides[i]) throw new InvalidOperationException("BuildTileContacts did not cover side " + i);
			block.slope(1); Collision.BuildTileContacts(new Vector2(tx, ty - 16f), 16, 16, contacts); block.slope(0);

			Vector2 empty = new Vector2((left + 2) * 16f, (top + 2) * 16f);
			foreach (float amount in new[] { 8f, 16f, 33f })
			{
				float distance = Collision.TileCollisionInStepsOf16(empty, Vector2.UnitX, amount, 16, 16);
				if (distance != amount) throw new InvalidOperationException("TileCollisionInStepsOf16 clear distance=" + distance + " expected=" + amount);
			}
			Rectangle changed;
			if (!Collision.TryChangingSizeFromBottomCenter(new Rectangle((int)empty.X, (int)empty.Y, 16, 16), 8, 8, out changed) || changed.Width != 8 || changed.Height != 8)
				throw new InvalidOperationException("TryChangingSize shrink failed: " + changed);
			if (!Collision.TryChangingSizeFromBottomCenter(new Rectangle((int)empty.X, (int)empty.Y, 16, 16), 32, 32, out changed) || changed.Width != 32 || changed.Height != 32)
				throw new InvalidOperationException("TryChangingSize clear growth failed: " + changed);
			TileGridBridge.Assign(Main.tile, left + 1, top + 2, new Tile()); Main.tile[left + 1, top + 2].type = (ushort)solid; Main.tile[left + 1, top + 2].active(true);
			TileGridBridge.Assign(Main.tile, left + 3, top + 2, new Tile()); Main.tile[left + 3, top + 2].type = (ushort)solid; Main.tile[left + 3, top + 2].active(true);
			if (Collision.TryChangingSizeFromBottomCenter(new Rectangle((int)empty.X, (int)empty.Y, 16, 16), 64, 16, out changed))
				throw new InvalidOperationException("TryChangingSize obstructed growth unexpectedly succeeded");

			if (!Collision.IsClearSpotTest(new Vector2((left + 8) * 16f, (top + 2) * 16f), 2f, 8, 8, false, false, 1, true, true))
				throw new InvalidOperationException("IsClearSpotTest rejected clear space");
			if (Collision.IsClearSpotTest(new Vector2(tx, ty), 16f, 16, 16))
				throw new InvalidOperationException("IsClearSpotTest accepted blocked space");
			for (int direction = 0; direction < 4; direction++)
				Collision.FindCollisionTile(direction, new Vector2(tx, ty), 16f, 32, 32, false, false, 1, true, true);
			if (!Collision.FindCollisionDirection(out int foundDirection, new Vector2(tx, ty), 16, 16) || foundDirection < 0 || foundDirection > 3)
				throw new InvalidOperationException("FindCollisionDirection failed, direction=" + foundDirection);
		}
		finally
		{
			for (int dx = 0; dx < span; dx++) for (int dy = 0; dy < span; dy++) TileGridBridge.Assign(Main.tile, left + dx, top + dy, saved[dx, dy]);
			Collision.up = savedUp; Collision.down = savedDown; Collision.stair = savedStair; Collision.stairFall = savedStairFall; Collision.sloping = savedSloping;
		}
		int[] expected = { 7, 3, 3, 2, 4, 1 };
		for (int i = 0; i < 6; i++)
		{
			long made = CollisionSearchBridge.CallCount(i) - calls[i], mismatch = CollisionSearchBridge.MismatchCount(i) - misses[i];
			if (made != expected[i] || mismatch != 0) throw new InvalidOperationException("collision-search sweep helper=" + i + " calls=" + made + " expected=" + expected[i] + " mismatches=" + mismatch);
		}
		Console.WriteLine("[ORACLE] collision-search sweep: contacts=7 steps=3 size=3 clear=2 tiles=4 direction=1, 0 mismatches, arena restored");
	}

	private static void AnyAdvancedCollisionSweep()
	{
		if(!TileGridBridge.On)return;
		int left=Math.Max(12,Math.Min(Main.maxTilesX-20,_rectX+108));int top=Math.Max(12,Math.Min(Main.maxTilesY-50,_rectY+108));const int span=9;
		Tile[,] saved=new Tile[span,span];bool savedUp=Collision.up,savedDown=Collision.down;
		long any0=AnyAdvancedCollisionBridge.AnyCalls,anyMiss0=AnyAdvancedCollisionBridge.AnyMismatches;
		long specific0=AnyAdvancedCollisionBridge.SpecificCalls,specificMiss0=AnyAdvancedCollisionBridge.SpecificMismatches;
		long advanced0=AnyAdvancedCollisionBridge.AdvancedCalls,advancedMiss0=AnyAdvancedCollisionBridge.AdvancedMismatches;
		int solid=-1,platform=-1;for(int i=0;i<Main.tileSolid.Length;i++){if(solid<0&&Main.tileSolid[i]&&!Main.tileSolidTop[i])solid=i;if(platform<0&&Main.tileSolidTop[i])platform=i;}
		if(solid<0||platform<0)throw new InvalidOperationException("any/advanced sweep lacks solid or solid-top rules");
		try
		{
			for(int dx=0;dx<span;dx++)for(int dy=0;dy<span;dy++){saved[dx,dy]=Main.tile[left+dx,top+dy];TileGridBridge.Assign(Main.tile,left+dx,top+dy,new Tile());}
			int x=left+4,y=top+4;float tx=x*16f,ty=y*16f;Tile block=Main.tile[x,y];block.type=(ushort)solid;block.active(true);
			void Expect(Vector2 got,Vector2 expected,string name){if(got!=expected)throw new InvalidOperationException(name+" result="+got+" expected="+expected);}
			Expect(Collision.AnyCollision(new Vector2(tx,ty-32f),new Vector2(0f,20f),16,16),new Vector2(0f,16f),"Any floor");
			Expect(Collision.AnyCollision(new Vector2(tx,ty+17f),new Vector2(0f,-10f),16,16),new Vector2(0f,-0.99f),"Any ceiling");
			Expect(Collision.AnyCollision(new Vector2(tx-32f,ty),new Vector2(20f,0f),16,16),new Vector2(16f,0f),"Any left wall");
			Expect(Collision.AnyCollision(new Vector2(tx+31f,ty),new Vector2(-20f,0f),16,16),new Vector2(-15f,0f),"Any right wall");
			block.type=0;Expect(Collision.AnyCollision(new Vector2(tx,ty-32f),new Vector2(0f,20f),16,16),new Vector2(0f,16f),"Any non-solid active");
			block.inActive(true);Expect(Collision.AnyCollision(new Vector2(tx,ty-32f),new Vector2(0f,20f),16,16),new Vector2(0f,20f),"Any actuated ignored");
			Expect(Collision.AnyCollision(new Vector2(tx,ty-32f),new Vector2(0f,20f),16,16,true),new Vector2(0f,16f),"Any actuated accepted");block.inActive(false);block.type=(ushort)solid;

			bool[] allow=new bool[Main.tileSolid.Length],deny=new bool[Main.tileSolid.Length];allow[solid]=true;allow[platform]=true;
			Expect(Collision.AnyCollisionWithSpecificTiles(new Vector2(tx,ty-32f),new Vector2(0f,20f),16,16,allow),new Vector2(0f,16f),"Specific allowed");
			Expect(Collision.AnyCollisionWithSpecificTiles(new Vector2(tx,ty-32f),new Vector2(0f,20f),16,16,deny),new Vector2(0f,20f),"Specific denied");
			block.inActive(true);Expect(Collision.AnyCollisionWithSpecificTiles(new Vector2(tx,ty-32f),new Vector2(0f,20f),16,16,allow),new Vector2(0f,20f),"Specific actuated ignored");
			Expect(Collision.AnyCollisionWithSpecificTiles(new Vector2(tx,ty-32f),new Vector2(0f,20f),16,16,allow,true),new Vector2(0f,16f),"Specific actuated accepted");block.inActive(false);
			block.halfBrick(true);Expect(Collision.AnyCollisionWithSpecificTiles(new Vector2(tx,ty-24f),new Vector2(0f,20f),16,16,allow),new Vector2(0f,16f),"Specific half brick");block.halfBrick(false);
			block.type=(ushort)platform;block.frameY=0;Expect(Collision.AnyCollisionWithSpecificTiles(new Vector2(tx-32f,ty),new Vector2(20f,0f),16,16,allow),new Vector2(20f,0f),"Specific solid-top side");
			Expect(Collision.AnyCollisionWithSpecificTiles(new Vector2(tx,ty-32f),new Vector2(0f,20f),16,16,allow),new Vector2(0f,16f),"Specific solid-top floor");
			block.type=(ushort)solid;Expect(Collision.AnyCollisionWithSpecificTiles(new Vector2(tx+31f,ty),new Vector2(-20f,0f),16,16,allow),new Vector2(-15f,0f),"Specific right wall");

			bool[] ignored=new bool[Main.tileSolid.Length];
			Expect(Collision.AdvancedTileCollision(ignored,new Vector2(tx,ty-32f),new Vector2(0f,20f),16,16),new Vector2(0f,16f),"Advanced floor");
			Expect(Collision.AdvancedTileCollision(ignored,new Vector2(tx,ty+17f),new Vector2(0f,-10f),16,16),new Vector2(0f,-0.99f),"Advanced ceiling");
			TileGridBridge.Assign(Main.tile,x-1,y,null);Expect(Collision.AdvancedTileCollision(ignored,new Vector2(tx-32f,ty),new Vector2(20f,0f),16,16),new Vector2(16f,0f),"Advanced null-neighbor wall");
			if(Main.tile[x-1,y]==null)throw new InvalidOperationException("Advanced C# compatibility neighbor was not initialized");
			Expect(Collision.AdvancedTileCollision(ignored,new Vector2(tx+31f,ty),new Vector2(-20f,0f),16,16),new Vector2(-15f,0f),"Advanced right wall");
			ignored[solid]=true;Expect(Collision.AdvancedTileCollision(ignored,new Vector2(tx,ty-32f),new Vector2(0f,20f),16,16),new Vector2(0f,20f),"Advanced ignored");ignored[solid]=false;
			Expect(Collision.AdvancedTileCollision(ignored,new Vector2(tx,ty-32f),new Vector2(0f,20f),16,16,false,false,-1),new Vector2(0f,15.99f),"Advanced reverse gravity");
			block.type=(ushort)platform;block.frameY=0;Expect(Collision.AdvancedTileCollision(ignored,new Vector2(tx,ty-32f),new Vector2(0f,20f),16,16,true,true),new Vector2(0f,20f),"Advanced platform fall-through");block.type=(ushort)solid;
			for(byte slope=1;slope<=4;slope++){block.slope(slope);Collision.AdvancedTileCollision(ignored,new Vector2(tx,ty-32f),new Vector2(4f,20f),16,16);}block.slope(0);
		}
		finally{for(int dx=0;dx<span;dx++)for(int dy=0;dy<span;dy++)TileGridBridge.Assign(Main.tile,left+dx,top+dy,saved[dx,dy]);Collision.up=savedUp;Collision.down=savedDown;}
		long any=AnyAdvancedCollisionBridge.AnyCalls-any0,anyMiss=AnyAdvancedCollisionBridge.AnyMismatches-anyMiss0;
		long specific=AnyAdvancedCollisionBridge.SpecificCalls-specific0,specificMiss=AnyAdvancedCollisionBridge.SpecificMismatches-specificMiss0;
		long advanced=AnyAdvancedCollisionBridge.AdvancedCalls-advanced0,advancedMiss=AnyAdvancedCollisionBridge.AdvancedMismatches-advancedMiss0;
		if(any!=7||specific!=8||advanced!=11||anyMiss!=0||specificMiss!=0||advancedMiss!=0)throw new InvalidOperationException("any/advanced sweep calls="+any+","+specific+","+advanced+" mismatches="+anyMiss+","+specificMiss+","+advancedMiss);
		Console.WriteLine("[ORACLE] any/advanced collision sweep: any=7 specific=8 advanced=11, 0 mismatches, arena and nulls restored");
	}

	private static void CollisionCompleteSweep()
	{
		if(!TileGridBridge.On)return;
		int left=Math.Max(12,Math.Min(Main.maxTilesX-20,_rectX+124)),top=Math.Max(12,Math.Min(Main.maxTilesY-60,_rectY+124));const int span=12;
		Tile[,] saved=new Tile[span,span];long r0=CollisionRemainderBridge.Calls,rm0=CollisionRemainderBridge.Mismatches,d0=CollisionEntityBridge.DownCalls,dm0=CollisionEntityBridge.DownMismatches,u0=CollisionEntityBridge.UpCalls,um0=CollisionEntityBridge.UpMismatches,h0=CollisionEffectsBridge.HitCalls,hm0=CollisionEffectsBridge.HitMismatches,s0=CollisionEffectsBridge.StickyCalls,sm0=CollisionEffectsBridge.StickyMismatches;
		try
		{
			for(int x=0;x<span;x++)for(int y=0;y<span;y++){saved[x,y]=Main.tile[left+x,top+y];TileGridBridge.Assign(Main.tile,left+x,top+y,new Tile());}
			int solid=Array.FindIndex(Main.tileSolid,v=>v);if(solid<0)throw new InvalidOperationException("collision completion sweep has no solid tile");
			Tile floor=Main.tile[left+5,top+6];floor.type=(ushort)solid;floor.active(true);
			Collision.CheckLinevLine(Vector2.Zero,new Vector2(10,10),new Vector2(0,10),new Vector2(10,0));
			Collision.CheckAABBvLineCollision(Vector2.Zero,new Vector2(10,10),new Vector2(-2,5),new Vector2(12,5));
			Collision.InTileBounds(5,5,0,0,10,10);Collision.GetTileRotation(new Vector2((left+5)*16, (top+6)*16));
			Entity edge=new NPC{position=new Vector2((left+4)*16,(top+4)*16),width=16,height=16};var points=new List<Point>();Collision.GetEntityEdgeTiles(points,edge);Collision.GetTilesIn(edge.position,edge.BottomRight);Collision.ExpandVertically(left+4,top+4,out _,out _,4,4);
			Collision.CanTileHurt(0,left+4,top+4,null);Collision.HurtTiles(edge.position,16,16,null);float[] samples=new float[3];Collision.LaserScan(edge.position,Vector2.UnitX,8,64,samples);
			Vector2 p=new Vector2((left+5)*16, (top+6)*16-30),v=new Vector2(0,1);float step=0,gfx=0;Collision.StepDown(ref p,ref v,16,16,ref step,ref gfx);v.X=2;Collision.StepUp(ref p,ref v,16,16,ref step,ref gfx);
			floor.type=229;Collision.StickyTiles(new Vector2((left+5)*16,(top+6)*16-8),Vector2.Zero,16,16);floor.type=(ushort)solid;Collision.HitTiles(new Vector2((left+5)*16,(top+6)*16-16),Vector2.Zero,16,16);Collision.HitTilesInACircle(new Vector2((left+5)*16,(top+6)*16-16),Vector2.Zero,16,16);
			floor.type=421;var item=new WorldItem();item.position=new Vector2((left+5)*16,(top+6)*16-16);item.width=16;item.height=16;Vector2 iv=Vector2.Zero;Collision.ApplyConveyorBeltMovementToVelocity(item,ref iv);Collision.StepConveyorBelt(item,1f);Collision.TryFindingConveyorBeltRising(item,1f);
			floor.type=443;floor.frameY=0;Collision.SwitchTiles(edge,edge.position,edge.width,edge.height,edge.position,2);
		}
		finally{for(int x=0;x<span;x++)for(int y=0;y<span;y++)TileGridBridge.Assign(Main.tile,left+x,top+y,saved[x,y]);}
		long rc=CollisionRemainderBridge.Calls-r0,rm=CollisionRemainderBridge.Mismatches-rm0,dc=CollisionEntityBridge.DownCalls-d0,dm=CollisionEntityBridge.DownMismatches-dm0,uc=CollisionEntityBridge.UpCalls-u0,um=CollisionEntityBridge.UpMismatches-um0,hc=CollisionEffectsBridge.HitCalls-h0,hm=CollisionEffectsBridge.HitMismatches-hm0,sc=CollisionEffectsBridge.StickyCalls-s0,sm=CollisionEffectsBridge.StickyMismatches-sm0;
		if(rc<10||dc<1||uc<1||hc<2||sc<1||rm+dm+um+hm+sm!=0)throw new InvalidOperationException("collision-complete sweep calls="+rc+","+dc+","+uc+","+hc+","+sc+" mismatches="+rm+","+dm+","+um+","+hm+","+sm);
		Console.WriteLine("[ORACLE] collision-complete sweep: readers="+rc+" stepDown="+dc+" stepUp="+uc+" hit="+hc+" sticky="+sc+", 0 mismatches, arena restored");
	}

	/// Exercises every public UnifiedRandom operation using private streams, never Main.rand.
	/// Boundary failures are included to prove they throw before either stream advances.
	private static void UnifiedRandomSweep()
	{
		long callsBefore = UnifiedRandomBridge.Calls;
		long mismatchesBefore = UnifiedRandomBridge.Mismatches;
		int[] seeds = { int.MinValue, -161803398, -1, 0, 1, 161803398, int.MaxValue };
		foreach (int seed in seeds)
		{
			var random = new UnifiedRandom(seed);
			for (int i = 0; i < 64; i++) random.Next();
			for (int i = 0; i < 32; i++) random.Next(0);
			for (int i = 0; i < 64; i++) random.Next(1 + i * 7919);
			int[] min = { int.MinValue, -1000, -1, 0, int.MaxValue - 1 };
			int[] max = { int.MaxValue, 1000, 0, 1, int.MaxValue };
			for (int i = 0; i < min.Length; i++) random.Next(min[i], max[i]);
			for (int i = 0; i < 64; i++) random.NextDouble();
			for (int i = 0; i < 16; i++) { random.Peek(); random.Next(); }
			foreach (int length in new[] { 0, 1, 2, 31, 256 }) random.NextBytes(new byte[length]);
			random.SetSeed(seed ^ 0x5a5a5a5a);
			random.Next();
			long before = UnifiedRandomBridge.Calls;
			try { random.Next(-1); throw new InvalidOperationException("UnifiedRandom.Next(-1) did not throw"); } catch (ArgumentOutOfRangeException) { }
			try { random.Next(1, 0); throw new InvalidOperationException("UnifiedRandom.Next(1,0) did not throw"); } catch (ArgumentOutOfRangeException) { }
			try { random.NextBytes(null); throw new InvalidOperationException("UnifiedRandom.NextBytes(null) did not throw"); } catch (ArgumentNullException) { }
			if (UnifiedRandomBridge.Calls != before) throw new InvalidOperationException("invalid RNG input advanced a native stream");
		}
		long calls = UnifiedRandomBridge.Calls - callsBefore;
		long mismatches = UnifiedRandomBridge.Mismatches - mismatchesBefore;
		if (calls == 0) throw new InvalidOperationException("UnifiedRandom sweep made no native calls");
		Console.WriteLine("[ORACLE] UnifiedRandom sweep: " + calls + " draws over " + seeds.Length + " seeds, " + mismatches + " mismatches");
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
		// The ambience server is built when the world loads, before this pin. Its first spawn timer is a
		// draw from Main.rand (AmbienceServer ctor -> ResetSpawnTime), so that timer took its value from
		// whatever the loading phase had left in the stream, and the loading phase is paced by the wall
		// clock (ForceUpdate runs Update while the world loads). A run whose timer expired early spawned
		// an ambience entity early, which drew from Main.rand at a run-specific tick (10a.6 repro: the
		// divergent runs' first spawn tick equals the tick their timer reached zero). Rebuilding it here
		// draws the timer from the pinned stream instead.
		Main.AmbienceServer = new Terraria.GameContent.Ambience.AmbienceServer();
		Console.WriteLine("[ORACLE] rng pinned, seed " + seed + "; wind counters fixed; ambience timer pinned");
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
			_luck = (PortDiagEnv.Get("ORACLE_LUCK") == "1") ? 1 : 0;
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
			_pickDriver = (PortDiagEnv.Get("ORACLE_PICK_DRIVER") == "0") ? 0 : 1;
		}
		return _pickDriver == 1;
	}

	/// `ORACLE_INPUT=1` turns on scripted item use. Off by default, so the default baseline is unchanged.
	private static bool InputScript()
	{
		if (_input == -1)
		{
			_input = (PortDiagEnv.Get("ORACLE_INPUT") == "1") ? 1 : 0;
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
		SimInput.FromScript(p);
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
			_activity = (PortDiagEnv.Get("ORACLE_NO_ACTIVITY") == "1") ? 0 : 1;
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
		// N32-012: the scripted player census (PlayerCensus.cs), PLAYER_CENSUS=1 only.
		PlayerCensus.Tick(t);
		// Plan 69, 7g6 s2: the light sweep scenario, LIGHT_SWEEP only.
		LightSweep.Tick(t);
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
		ProjectileBridge.Report();
		ProjectileBridge.ReportAiCensus();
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
	}
}
