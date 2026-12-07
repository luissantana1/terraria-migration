using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria.ID;

namespace Terraria.PortDiag;

// Plan 69, 7c part 2, step 4: the NPC frame interaction fixture. NPC_FRAME_FIXTURE=1 (server, in a census arena run with
// PLAYER_CENSUS=1) spawns every type the frame simulation covers next to the scripted player, a few at a time, lets them
// target, turn and attack for NPC_FRAME_FIXTURE_LIFE ticks, then despawns everything it spawned (and any NPC created
// meanwhile, such as worm or boss children). Per tick from NPC_FRAME_FIXTURE_START it appends one JSON line to
// NPC_FRAME_FIXTURE_LOG: the player's position, velocity and life, and every active NPC's who, type, position, velocity,
// life and direction. The frame fields are in NPC_FRAME_DUMP (NpcFrameDump.cs and frame_sim::dump).
//
// Knobs: NPC_FRAME_FIXTURE_START (default 200), NPC_FRAME_FIXTURE_BATCH (6 types per batch), NPC_FRAME_FIXTURE_LIFE (300
// ticks per batch), NPC_FRAME_FIXTURE_SPACING (48 px between spawn points). The covered set is the same test as
// frame_sim::covers (npc/frame_sim.rs): 430-436, 591, 494, 495, 469, 620, 461, 586, 472, 521, 576, 577, 668, and the
// aiStyle 39 types except 417. Harness only; it changes the game state only by spawning and despawning NPCs.
internal static class NpcFrameFixture
{
	private static int _state; // 0 unknown, 1 on, -1 off
	private static int _start, _batch, _life, _spacing;
	private static string _log;
	private static List<int> _types;
	private static bool[] _keep;
	private static readonly List<int> _spawned = new List<int>();
	private static int _ended;
	private static readonly List<string> _batchNotes = new List<string>();

	internal static bool On
	{
		get
		{
			if (_state == 0)
			{
				_state = PortDiagEnv.Get("NPC_FRAME_FIXTURE") == "1" ? 1 : -1;
				if (_state == 1)
				{
					_start = IntEnv("NPC_FRAME_FIXTURE_START", 200);
					_batch = IntEnv("NPC_FRAME_FIXTURE_BATCH", 6);
					_life = IntEnv("NPC_FRAME_FIXTURE_LIFE", 300);
					_spacing = IntEnv("NPC_FRAME_FIXTURE_SPACING", 48);
					_log = PortDiagEnv.Get("NPC_FRAME_FIXTURE_LOG");
					if (string.IsNullOrEmpty(_log)) _log = null;
				}
			}
			return _state == 1;
		}
	}

	private static int IntEnv(string name, int fallback) => int.TryParse(PortDiagEnv.Get(name), out int v) ? v : fallback;

	// The covered types, from the NPC's own defaults (aiStyle is set by SetDefaults).
	private static List<int> CoveredTypes()
	{
		var list = new List<int>();
		for (int t = 1; t < NPCID.Count; t++)
		{
			NPC probe = new NPC();
			try { probe.SetDefaults(t); } catch (Exception) { continue; }
			bool covered = (t >= 430 && t <= 436) || t == 591 || t == 494 || t == 495 || t == 469 || t == 620 || t == 461
				|| t == 586 || t == 472 || t == 521 || t == 576 || t == 577 || t == 668
				|| (probe.aiStyle == 39 && t != 417);
			if (covered) list.Add(t);
		}
		return list;
	}

	// Called once per oracle tick, from NpcBridge.AiCensusTick (after the census, so the census flag is not needed).
	internal static void Tick(long tick)
	{
		if (!On) return;
		if (_types == null)
		{
			_types = CoveredTypes();
			_keep = new bool[Main.maxNPCs];
			for (int i = 0; i < Main.maxNPCs; i++) _keep[i] = Main.npc[i] != null && Main.npc[i].active;
			Console.WriteLine("[NPC-FIXTURE] covered types=" + _types.Count + " start=" + _start + " batch=" + _batch + " life=" + _life);
		}
		if (tick < _start) return;
		int phaseTick = (int)(tick - _start);
		int nBatches = (_types.Count + _batch - 1) / _batch;
		int window = nBatches * _life;
		if (phaseTick >= window + 1)
		{
			if (_ended == 0)
			{
				Despawn();
				_ended = 1;
				Console.WriteLine("[NPC-FIXTURE] done: batches=" + nBatches + " spawned=" + _batchNotes.Count + " notes=" + string.Join(" | ", _batchNotes));
			}
			return;
		}
		if (phaseTick % _life == 0)
		{
			Despawn();
			int b = phaseTick / _life;
			if (b < nBatches) SpawnBatch(b, tick);
		}
		Log(tick);
	}

	private static void SpawnBatch(int b, long tick)
	{
		Player p = Main.player[0];
		if (p == null || !p.active) { _batchNotes.Add("b" + b + ":noplayer"); return; }
		int first = b * _batch;
		var sb = new StringBuilder("b" + b + "@" + tick + ":");
		for (int k = 0; k < _batch && first + k < _types.Count; k++)
		{
			int type = _types[first + k];
			int x = (int)p.Center.X + (k - (_batch - 1) / 2) * _spacing;
			int y = (int)p.position.Y - 24;
			try
			{
				int slot = NPC.NewNPC(NPC.GetSpawnSourceForNaturalSpawn(), x, y, type);
				if (slot >= 0 && slot < Main.maxNPCs && Main.npc[slot].active) { _spawned.Add(slot); sb.Append(' ').Append(type).Append('@').Append(slot); }
				else sb.Append(' ').Append(type).Append(":fail");
			}
			catch (Exception e)
			{
				sb.Append(' ').Append(type).Append(":threw ").Append(e.GetType().Name);
			}
		}
		_batchNotes.Add(sb.ToString());
	}

	// Deactivates every NPC that was not active when the fixture started (its own spawns and their children).
	private static void Despawn()
	{
		for (int i = 0; i < Main.maxNPCs; i++)
		{
			if (_keep[i] || Main.npc[i] == null || !Main.npc[i].active) continue;
			Main.npc[i].active = false;
		}
		_spawned.Clear();
		NpcBridge.InvalidateContext();
	}

	private static void Log(long tick)
	{
		if (_log == null) return;
		Player p = Main.player[0];
		var sb = new StringBuilder();
		sb.Append("{\"tick\":").Append(tick);
		if (p != null)
		{
			sb.Append(",\"px\":").Append(p.position.X.ToString("R")).Append(",\"py\":").Append(p.position.Y.ToString("R"))
			  .Append(",\"vx\":").Append(p.velocity.X.ToString("R")).Append(",\"vy\":").Append(p.velocity.Y.ToString("R"))
			  .Append(",\"life\":").Append(p.statLife).Append(",\"dead\":").Append(p.dead ? 1 : 0);
		}
		sb.Append(",\"npc\":[");
		bool first = true;
		for (int i = 0; i < Main.maxNPCs; i++)
		{
			NPC n = Main.npc[i];
			if (n == null || !n.active) continue;
			if (!first) sb.Append(',');
			first = false;
			sb.Append('[').Append(i).Append(',').Append(n.type).Append(',')
			  .Append(n.position.X.ToString("R")).Append(',').Append(n.position.Y.ToString("R")).Append(',')
			  .Append(n.velocity.X.ToString("R")).Append(',').Append(n.velocity.Y.ToString("R")).Append(',')
			  .Append(n.life).Append(',').Append(n.direction).Append(']');
		}
		sb.Append("]}\n");
		File.AppendAllText(_log, sb.ToString());
	}
}
