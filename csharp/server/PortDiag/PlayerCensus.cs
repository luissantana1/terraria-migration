// N32-012 (plans/58-player-module-roadmap.md): the player census, `PLAYER_CENSUS=1`.
//
// The headless oracle's synthetic player (SyntheticPlayer.cs, slot 0) is a remote player: Main.myPlayer is 255, so
// ResetControls and the local-input block never run for it, and its controls keep whatever value they were given. This
// script sets them directly, every tick, from Oracle.Activity (before UpdatePlayers), over a fixed schedule, so the
// movement and Update paths run: walking, running, jumps, slopes and stairs, platforms, a long fall, a grappling hook,
// spikes, a rope, a double jump, wings, the flying carpet, a dash, water, lava (immune), honey, shimmer, and a death and
// respawn.
//
// It builds its own arena at runtime, in the oracle's world copy only (the oracle never saves: autoSave is off and the
// run ends through Environment.Exit): a box of the sky beside spawn is cleared and gets a floor, a ceiling for the hook,
// a rope, a ramp with slopes and half bricks, stairs, a spike patch, a platform row and four liquid pools. Everything is tick-keyed, so the run
// is reproducible; each phase starts by teleporting the player to a fixed spot with zero velocity, so one phase's outcome
// cannot shift the next one's start.
//
// Remote-player limits of the server (pristine behaviour, not the script's), and what the script does instead, as a
// client's packets would: QuickGrapple runs only for the local player and the server cannot spawn or latch a remote
// owner's hook, so the hook arrives as MessageBuffer case 27 does, already latched (ai[0] = 2); a dead remote player is
// only respawned by its client, so the script calls Spawn itself; the Shimmer buff is given by the local player to
// itself, so the script adds it. Still out of reach on the server: the input block, touch damage (ApplyTouchDamage),
// cracked brick / ice breaking, the shimmer unstuck helpers (all inside `Main.myPlayer == whoAmI` blocks), wind, mounts.
//
// Report at exit: `[PLAYER-CENSUS] entries native/managed/failures: ...` (every hooked entry, both arms: without
// PLAYER_LIVE the managed calls are counted too, PlayerBridge.CensusCounting), the per-unit totals, the body segments,
// and one `[PLAYER-CENSUS] phase` line per phase with what the player did (flags seen, x range, lowest point, ...).
// Opt-in: nothing here runs, and nothing is counted, without PLAYER_CENSUS=1, so the default arm's hash is unchanged.
using System;
using System.Collections.Generic;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.ID;

namespace Terraria.PortDiag;

internal static class PlayerCensus
{
	internal static readonly bool On = PortDiagEnv.Get("PLAYER_CENSUS") == "1";

	private const long BuildTick = 35L, FirstTick = 40L;

	// Arena geometry, in tiles, relative to (_ax, _floor): _floor is the walking row (its top is the ground).
	private static int _ax, _floor;
	private static bool _built;
	private static string _buildNote = "not built";

	private sealed class Phase
	{
		internal string Name;
		internal int Length;
		internal Action<Player> Setup;
		internal Action<Player, int> Controls; // (player, tick within the phase)
		internal Action<Player> Teardown;
		// Observations, read at the start of each tick (the previous tick's update).
		internal int Ticks, MinX = int.MaxValue, MaxX = int.MinValue, MaxY = int.MinValue, MinY = int.MaxValue;
		internal float MaxFallSpeed, MaxSpeedX;
		internal int LastCarpetTime;
		internal readonly SortedSet<string> Seen = new SortedSet<string>();
	}

	private static List<Phase> _phases;
	private static int _phaseIndex = -1;
	private static long _phaseStart;
	private static int _hook = -1;
	private static bool _respawned;

	private static Phase P(string name, int length, Action<Player> setup, Action<Player, int> controls, Action<Player> teardown = null)
		=> new Phase { Name = name, Length = length, Setup = setup, Controls = controls, Teardown = teardown };

	private static void Place(Player p, int tileX, int tileYFeet)
	{
		// Feet on the top of row tileYFeet (the player's bottom edge at tileYFeet * 16).
		p.position = new Vector2(tileX * 16 + 8 - p.width / 2, tileYFeet * 16 - p.height);
		p.velocity = Vector2.Zero;
		p.fallStart = (int)(p.position.Y / 16f);
		p.fallStart2 = p.fallStart;
		p.statLife = p.statLifeMax2 > 0 ? p.statLifeMax2 : p.statLifeMax;
		p.immune = false;
		p.immuneTime = 0;
	}

	private static void Equip(Player p, int slot, int itemType)
	{
		p.armor[slot] = new Item();
		p.armor[slot].SetDefaults(itemType);
	}

	private static void Unequip(Player p, int slot)
	{
		p.armor[slot] = new Item();
	}

	private static void Jump(Player p, int r, int from, int to)
	{
		if (r >= from && r < to) p.controlJump = true;
	}

	private static List<Phase> Schedule()
	{
		int fx = _floor;
		return new List<Phase>
		{
			P("walk", 90, p => Place(p, _ax + 15, fx), (p, r) => { p.controlRight = r < 40; p.controlLeft = r >= 40 && r < 80; }),
			P("run", 100, p => { Place(p, _ax + 4, fx); Equip(p, 3, ItemID.HermesBoots); }, (p, r) => { p.controlRight = r < 55; p.controlLeft = r >= 55 && r < 95; }, p => Unequip(p, 3)),
			P("jumps", 150, p => Place(p, _ax + 15, fx), (p, r) =>
			{
				Jump(p, r, 0, 2);          // short tap
				Jump(p, r, 45, 80);        // held
				Jump(p, r, 110, 140);      // held while walking
				p.controlRight = r >= 105 && r < 145;
			}),
			P("slopes-stairs", 300, p => Place(p, _ax + 29, fx), (p, r) => { p.controlRight = r < 145; p.controlLeft = r >= 150 && r < 295; p.controlDown = r >= 60 && r < 90; }),
			P("platform-drop", 70, p => Place(p, _ax + 70, fx - 8), (p, r) => { p.controlDown = r >= 20 && r < 30; }),
			P("spikes", 40, p => Place(p, _ax + 62, fx - 1), (p, r) => { p.controlRight = r >= 20 && r < 24; }),
			P("high-fall", 90, p => Place(p, _ax + 72, fx - 45), (p, r) => { }),
			P("grapple", 150, p => { Place(p, _ax + 15, fx); _hook = SpawnHook(p, _ax + 18, fx - 14); }, (p, r) =>
			{
				Jump(p, r, 60, 62);        // jumping releases the hook (GrappleMovement)
				if (r == 85) _hook = SpawnHook(p, _ax + 12, fx - 14);
				if (r == 125) KillHook();
				p.controlLeft = r >= 90 && r < 110;
			}, p => KillHook()),
			P("rope", 120, p => Place(p, _ax + 5, fx), (p, r) =>
			{
				p.controlUp = r < 40 || (r >= 65 && r < 85);
				p.controlRight = r >= 45 && r < 50;
				p.controlLeft = r >= 55 && r < 60;
				p.controlDown = r >= 85 && r < 95;
				Jump(p, r, 100, 103);      // let go
			}),
			P("double-jump", 80, p => { Place(p, _ax + 15, fx); Equip(p, 3, ItemID.CloudinaBottle); }, (p, r) => { Jump(p, r, 0, 15); Jump(p, r, 22, 40); }, p => Unequip(p, 3)),
			P("wings", 180, p => { Place(p, _ax + 15, fx); Equip(p, 3, ItemID.AngelWings); }, (p, r) =>
			{
				Jump(p, r, 0, 100);        // jump, then fly up (the ceiling at -14 stops it)
				p.controlRight = r >= 40 && r < 70;
				p.controlLeft = r >= 70 && r < 100;
				Jump(p, r, 120, 160);      // glide down
				p.controlDown = r >= 160 && r < 170;
			}, p => Unequip(p, 3)),
			P("carpet", 100, p => { Place(p, _ax + 15, fx - 10); Equip(p, 3, ItemID.FlyingCarpet); }, (p, r) => { Jump(p, r, 5, 80); p.controlRight = r >= 30 && r < 60; }, p => Unequip(p, 3)),
			P("dash", 90, p => { Place(p, _ax + 8, fx); Equip(p, 3, ItemID.Tabi); }, (p, r) =>
			{
				p.controlRight = (r >= 0 && r < 3) || (r >= 7 && r < 10);
				p.controlLeft = (r >= 45 && r < 48) || (r >= 52 && r < 55);
			}, p => Unequip(p, 3)),
			P("water", 180, p => Place(p, _ax + 90, fx + 4), (p, r) => { Jump(p, r, 60, 70); Jump(p, r, 80, 120); p.controlRight = r >= 120 && r < 150; p.controlLeft = r >= 150 && r < 175; }),
			P("lava-immune", 100, p => { p.AddBuff(BuffID.ObsidianSkin, 3600); Place(p, _ax + 106, fx + 4); }, (p, r) => { Jump(p, r, 40, 70); p.controlRight = r >= 70 && r < 90; }, p => ClearBuffs(p)),
			P("honey", 80, p => Place(p, _ax + 122, fx + 4), (p, r) => { Jump(p, r, 20, 60); p.controlLeft = r >= 40 && r < 70; }),
			P("shimmer", 140, p => Place(p, _ax + 138, fx + 4), (p, r) =>
			{
				p.controlRight = r >= 20 && r < 40;
				// Only the local player gives itself the Shimmer buff on contact (Player.cs:27942); a client syncs it to
				// the server. The script stands in for that sync, so the shimmering path (falling through tiles) runs.
				if (r == 10) p.AddBuff(BuffID.Shimmer, 90);
			}, p => { ClearBuffs(p); Place(p, _ax + 15, fx); }),
			P("death-respawn", 130, p => Place(p, _ax + 15, fx), (p, r) =>
			{
				if (r == 2) p.KillMe(PlayerDeathReason.ByCustomReason("PLAYER_CENSUS"), 9999.0, 0);
				// A remote player respawns when its client says so (MessageBuffer case 12 calls Spawn); the script is
				// that client, with a short timer.
				if (r == 3 && p.dead) p.respawnTimer = 30;
				if (p.dead && p.respawnTimer <= 0) { p.Spawn(PlayerSpawnContext.ReviveFromDeath); _respawned = !p.dead; Place(p, _ax + 15, fx); }
				p.controlRight = !p.dead && r >= 90 && r < 110;
			}),
		};
	}

	private static void ClearBuffs(Player p)
	{
		for (int b = 0; b < Player.maxBuffs; b++)
		{
			p.buffType[b] = 0;
			p.buffTime[b] = 0;
		}
	}

	private static int _hookKeys;

	private static int SpawnHook(Player p, int tileX, int tileY)
	{
		Tile t = Main.tile[tileX, tileY];
		if (t == null || !t.active()) throw new InvalidOperationException("PLAYER_CENSUS: no ceiling tile at " + tileX + "," + tileY);
		// The server cannot spawn a projectile for a remote owner (NewProjectile returns 1000 unless Owner == myPlayer), so
		// the hook arrives the way a client's hook does: MessageBuffer case 27 (NewProjectileSetup with the client's key,
		// SetDefaults, owner, position, ai, FinalizeProjectile), already latched (ai[0] = 2) as the client's sync of a hook
		// that hit a tile leaves it.
		ProjectileKey key = new ProjectileKey(p.whoAmI, 900 + (_hookKeys++ % 100), 1);
		Projectile h = Projectile.NewProjectileSetup(key);
		if (h == null) return -1;
		h.SetDefaults(ProjectileID.Hook);
		h.owner = p.whoAmI;
		h.Center = new Vector2(tileX * 16 + 8, tileY * 16 + 8);
		h.velocity = Vector2.Zero;
		h.damage = 0;
		h.knockBack = 0f;
		for (int k = 0; k < Projectile.maxAI; k++) h.ai[k] = 0f;
		h.ai[0] = 2f;
		h.FinalizeProjectile();
		return h.whoAmI;
	}

	private static void KillHook()
	{
		if (_hook >= 0 && _hook < Main.maxProjectiles && Main.projectile[_hook].active && Main.projectile[_hook].type == ProjectileID.Hook) Main.projectile[_hook].Kill();
		_hook = -1;
	}

	// ---- arena -------------------------------------------------------------------------------------------------

	private static Tile At(int x, int y)
	{
		Tile t = Main.tile[x, y];
		if (t == null) throw new InvalidOperationException("PLAYER_CENSUS: null tile at " + x + "," + y);
		return t;
	}

	private static void Solid(int x, int y, ushort type = TileID.GrayBrick, byte slope = 0, bool half = false)
	{
		Tile t = At(x, y);
		t.ClearEverything();
		t.type = type;
		t.active(active: true);
		if (slope != 0) t.slope(slope);
		if (half) t.halfBrick(halfBrick: true);
	}

	private static void Fill(int x, int y, int liquidType)
	{
		Tile t = At(x, y);
		t.ClearEverything();
		t.liquid = byte.MaxValue;
		t.liquidType(liquidType);
	}

	private static void Build()
	{
		int width = 152;
		int x0 = Main.spawnTileX + 70;
		if (x0 + width + 50 >= Main.maxTilesX) x0 = Main.spawnTileX - 70 - width;
		_ax = x0;
		_floor = Main.spawnTileY - 40;
		int top = _floor - 60, bottom = _floor + 12;
		if (_ax < 50 || top < 50 || bottom >= Main.maxTilesY - 50) throw new InvalidOperationException("PLAYER_CENSUS: arena out of the world (" + _ax + "," + top + ")");
		for (int x = _ax - 2; x <= _ax + width; x++)
			for (int y = top; y <= bottom; y++)
				At(x, y).ClearEverything();
		// Floor (two rows) and end walls.
		for (int x = _ax - 1; x <= _ax + width - 1; x++) { Solid(x, _floor); Solid(x, _floor + 1); }
		for (int y = _floor - 50; y < _floor; y++) { Solid(_ax - 1, y); Solid(_ax + width - 1, y); }
		// Hook ceiling over the start area (x 2..28, row floor-14).
		for (int x = _ax + 2; x <= _ax + 28; x++) Solid(x, _floor - 14);
		// Ramp: up with slopes (x 32..37, heights 1..6), plateau, down with slopes (x 43..48), half bricks on the edges.
		for (int k = 0; k < 6; k++)
		{
			int h = k + 1;
			for (int y = 1; y <= h; y++) Solid(_ax + 32 + k, _floor - y, TileID.GrayBrick, y == h ? (byte)2 : (byte)0);
		}
		for (int x = _ax + 38; x <= _ax + 42; x++) for (int y = 1; y <= 6; y++) Solid(x, _floor - y);
		for (int k = 0; k < 6; k++)
		{
			int h = 6 - k;
			for (int y = 1; y <= h; y++) Solid(_ax + 43 + k, _floor - y, TileID.GrayBrick, y == h ? (byte)1 : (byte)0);
		}
		Solid(_ax + 31, _floor - 1, TileID.GrayBrick, 0, half: true);
		Solid(_ax + 49, _floor - 1, TileID.GrayBrick, 0, half: true);
		// Plain stairs (one-tile steps, no slopes): up x 51..55, down x 56..60.
		for (int k = 0; k < 5; k++) for (int y = 1; y <= k + 1; y++) Solid(_ax + 51 + k, _floor - y);
		for (int k = 0; k < 5; k++) for (int y = 1; y <= 5 - k; y++) Solid(_ax + 56 + k, _floor - y);
		// Rope column hanging from the ceiling (x 5, rows floor-13..floor-3) and a spike patch on the floor (x 61..63).
		for (int y = _floor - 13; y <= _floor - 3; y++) Solid(_ax + 5, y, TileID.Rope);
		for (int x = _ax + 61; x <= _ax + 63; x++) Solid(x, _floor - 1, TileID.Spikes);
		// Platform row (x 64..76, row floor-8).
		for (int x = _ax + 64; x <= _ax + 76; x++) Solid(x, _floor - 8, TileID.Platforms);
		// Pools: interior x px..px+11, rows floor..floor+5, bottom floor+6, side walls px-1 / px+12.
		int[] pools = { _ax + 84, _ax + 100, _ax + 116, _ax + 132 };
		for (int k = 0; k < pools.Length; k++)
		{
			int px = pools[k];
			for (int y = _floor; y <= _floor + 6; y++) { Solid(px - 1, y); Solid(px + 12, y); }
			for (int x = px - 1; x <= px + 12; x++) Solid(x, _floor + 6);
			for (int x = px; x <= px + 11; x++) for (int y = _floor; y <= _floor + 5; y++) Fill(x, y, k); // 0 water, 1 lava, 2 honey, 3 shimmer
		}
		_built = true;
		_buildNote = "arena x " + _ax + ".." + (_ax + width) + " floor row " + _floor + " (spawn " + Main.spawnTileX + "," + Main.spawnTileY + ")";
		Console.WriteLine("[PLAYER-CENSUS] " + _buildNote);
	}

	// ---- per tick ----------------------------------------------------------------------------------------------

	/// From Oracle.Activity, every tick, before UpdatePlayers.
	internal static void Tick(long t)
	{
		if (!On) return;
		if (t == BuildTick)
		{
			if (!SyntheticPlayer.Wanted) throw new InvalidOperationException("PLAYER_CENSUS needs the synthetic player (SYNTH_PLAYER=0 is set)");
			if (Main.myPlayer != 255) throw new InvalidOperationException("PLAYER_CENSUS: Main.myPlayer is " + Main.myPlayer + ", expected 255; the control injection assumes a remote player");
			Build();
			_phases = Schedule();
		}
		if (!_built || t < FirstTick || _phaseIndex >= _phases.Count) return;
		Player p = Main.player[SyntheticPlayer.Slot];
		if (_phaseIndex >= 0) Observe(_phases[_phaseIndex], p);
		if (_phaseIndex < 0 || t - _phaseStart >= _phases[_phaseIndex].Length)
		{
			if (_phaseIndex >= 0) _phases[_phaseIndex].Teardown?.Invoke(p);
			_phaseIndex++;
			_phaseStart = t;
			if (_phaseIndex >= _phases.Count) { Release(p); return; }
			_phases[_phaseIndex].Setup(p);
		}
		Release(p);
		_phases[_phaseIndex].Controls(p, (int)(t - _phaseStart));
	}

	private static void Release(Player p)
	{
		p.controlLeft = p.controlRight = p.controlUp = p.controlDown = p.controlJump = p.controlHook = false;
	}

	private static void Observe(Phase ph, Player p)
	{
		ph.Ticks++;
		int tx = (int)((p.position.X + p.width * 0.5f) / 16f) - _ax, ty = (int)((p.position.Y + p.height) / 16f) - _floor;
		ph.MinX = Math.Min(ph.MinX, tx); ph.MaxX = Math.Max(ph.MaxX, tx);
		ph.MinY = Math.Min(ph.MinY, ty); ph.MaxY = Math.Max(ph.MaxY, ty);
		ph.MaxFallSpeed = Math.Max(ph.MaxFallSpeed, p.velocity.Y);
		if (p.velocity.Y == 0f && p.velocity.X != 0f) ph.Seen.Add("walk");
		ph.MaxSpeedX = Math.Max(ph.MaxSpeedX, Math.Abs(p.velocity.X));
		if (p.jump > 0) ph.Seen.Add("jump");
		if (p.wet) ph.Seen.Add("wet");
		if (p.lavaWet) ph.Seen.Add("lava");
		if (p.honeyWet) ph.Seen.Add("honey");
		if (p.shimmerWet) ph.Seen.Add("shimmerWet");
		if (p.shimmering) ph.Seen.Add("shimmering");
		if (p.lavaImmune) ph.Seen.Add("lavaImmune");
		if (p.breath < p.breathMax) ph.Seen.Add("breath");
		if (p.grapCount > 0) ph.Seen.Add("grapple");
		if (p.wings > 0 && p.wingTime < p.wingTimeMax) ph.Seen.Add("flew");
		if (p.carpetTime > 0 && p.carpetTime < ph.LastCarpetTime) ph.Seen.Add("carpet");
		ph.LastCarpetTime = p.carpetTime;
		if (p.dashDelay != 0) ph.Seen.Add("dash");
		if (p.isPerformingJump_Cloud) ph.Seen.Add("cloud");
		if (p.slideDir != 0) ph.Seen.Add("wallslide");
		if (p.dead) ph.Seen.Add("dead");
		if (p.pulley) ph.Seen.Add("rope");
		if (_respawned && !p.dead) ph.Seen.Add("respawned");
		if (_hook >= 0) { Projectile h = Main.projectile[_hook]; ph.Seen.Add(h.active && h.type == ProjectileID.Hook ? "hookAi" + (int)h.ai[0] : "hookGone"); }
		if (p.statLife < p.statLifeMax2) ph.Seen.Add("hurt");
		if (p.gfxOffY != 0f) ph.Seen.Add("stepOffset");
		if (p.controlDown && p.velocity.Y > 0f) ph.Seen.Add("dropDown");
	}

	// ---- report ------------------------------------------------------------------------------------------------

	private static List<(int Id, string Name)> Entries()
	{
		List<(int, string)> list = new List<(int, string)>();
		foreach (FieldInfo f in typeof(PlayerEntry).GetFields(BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public))
		{
			if (!f.IsLiteral || f.FieldType != typeof(int) || f.Name == "Slots" || f.Name == "SelfTest") continue;
			list.Add(((int)f.GetRawConstantValue(), f.Name));
		}
		list.Sort((a, b) => a.Item1.CompareTo(b.Item1));
		return list;
	}

	/// At exit, from the oracle's exit path.
	internal static void Report()
	{
		if (!On) return;
		long native = 0, managed = 0, failures = 0;
		List<string> perEntry = new List<string>(), unreached = new List<string>();
		long[] un = new long[13], um = new long[13], uf = new long[13];
		foreach (var (id, name) in Entries())
		{
			long n = PlayerBridge.NativeCalls(id), m = PlayerBridge.ManagedCalls(id), f = PlayerBridge.Failures(id);
			native += n; managed += m; failures += f;
			int u = id / 16;
			if (u < 13) { un[u] += n; um[u] += m; uf[u] += f; }
			if (n + m + f == 0) unreached.Add(id + "-" + name);
			else perEntry.Add(id + "-" + name + ":" + n + "/" + m + "/" + f);
		}
		List<string> units = new List<string>();
		for (int u = 1; u < 13; u++) if (u == 1 || u >= 6) units.Add(u + "-" + PlayerBridge.UnitName(u) + ":" + un[u] + "/" + um[u] + "/" + uf[u]);
		string segments = "";
		for (int k = 0; k < 5; k++) segments += (k == 0 ? "" : " ") + (k + 1) + ":" + PlayerBridge.BodySegmentRuns(k) + "/" + PlayerBridge.BodySegmentFailures(k);
		Console.WriteLine("[PLAYER-CENSUS] live=" + (PortDiagEnv.PlayerLive ? 1 : 0) + " phases=" + Math.Min(_phaseIndex, _phases == null ? 0 : _phases.Count) + "/" + (_phases == null ? 0 : _phases.Count)
			+ " nativeCalls=" + native + " managedCalls=" + managed + " failures=" + failures + " " + _buildNote);
		Console.WriteLine("[PLAYER-CENSUS] entries native/managed/failures: " + string.Join(" ", perEntry));
		Console.WriteLine("[PLAYER-CENSUS] unreached entries: " + (unreached.Count == 0 ? "none" : string.Join(" ", unreached)));
		Console.WriteLine("[PLAYER-CENSUS] units native/managed/failures: " + string.Join(" ", units) + " (units 1-5 are entry 16; body segments yielded/failed " + segments + ")");
		if (_phases == null) return;
		foreach (Phase ph in _phases)
		{
			Console.WriteLine("[PLAYER-CENSUS] phase " + ph.Name + ": ticks=" + ph.Ticks + " x=" + (ph.Ticks == 0 ? "-" : ph.MinX + ".." + ph.MaxX) + " feetRow=" + (ph.Ticks == 0 ? "-" : ph.MinY + ".." + ph.MaxY)
				+ " maxFallSpeed=" + ph.MaxFallSpeed.ToString("0.00") + " maxSpeedX=" + ph.MaxSpeedX.ToString("0.00") + " seen=" + (ph.Seen.Count == 0 ? "none" : string.Join(",", ph.Seen)));
		}
	}
}
