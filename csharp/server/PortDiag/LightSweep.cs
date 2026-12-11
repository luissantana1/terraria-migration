using System;
using System.Collections.Generic;
using Microsoft.Xna.Framework;
using Terraria.ID;

namespace Terraria.PortDiag;

// Plan 69, 7g6 s2: the light sweep scenario, `LIGHT_SWEEP=all|npc|proj|item` (a comma list). One run exercises the entity
// update paths that call Lighting.AddLight: every NPC type, every projectile type and every item type is spawned in the
// open sky above the world's surface, in batches (NPCs 25 for 100 ticks, projectiles 40 for 60, items 100 for 20), left to
// run its own update, and removed at the end of its batch. With LIGHT_RECORD=<path> the recorder (LightRecorder.cs) logs
// each AddLight under the entity type that made it. The same scenario runs on the vanilla path and on the port
// (SIM_LIVE, SIM_EFFECTS, the native modules), and tools/light-compare-sites.py compares the two logs by name.
// Opt-in: nothing here runs without LIGHT_SWEEP.
internal static class LightSweep
{
	private static readonly string Spec = PortDiagEnv.Get("LIGHT_SWEEP");
	internal static bool On => !string.IsNullOrEmpty(Spec);
	private const long FirstTick = 100L;

	private sealed class Batch
	{
		internal char Kind; // n, p, i
		internal int From, To, Length;
		internal long Start;
		internal int Seed;
	}

	private static List<Batch> _batches;
	private static int _current = -1;
	private static readonly List<int> _spawned = new List<int>();
	internal static long LastTick;

	private static void Plan()
	{
		_batches = new List<Batch>();
		long t = FirstTick;
		bool all = Spec == "1" || Spec.Contains("all");
		void Add(char kind, int count, int per, int length)
		{
			for (int from = 0; from < count; from += per)
			{
				_batches.Add(new Batch { Kind = kind, From = from, To = Math.Min(count, from + per), Length = length, Start = t });
				t += length;
			}
		}
		// LIGHT_SWEEP_ONLY=n135,p100,i58: one entity per batch, the random stream reseeded at the batch start on both sides, so
		// the two runs start every batch from the same state (the compare is exact per name).
		string only = PortDiagEnv.Get("LIGHT_SWEEP_ONLY");
		if (!string.IsNullOrEmpty(only))
		{
			foreach (string tok in only.Split(','))
			{
				if (tok.Length < 2) continue;
				char kind = tok[0];
				int type = int.Parse(tok.Substring(1));
				int length = kind == 'n' ? 100 : kind == 'p' ? 60 : 20;
				_batches.Add(new Batch { Kind = kind, From = type, To = type + 1, Length = length, Start = t, Seed = 7000 + _batches.Count });
				t += length;
			}
			LastTick = t;
			return;
		}
		if (all || Spec.Contains("npc")) Add('n', NPCID.Count, 25, 100);
		if (all || Spec.Contains("proj")) Add('p', ProjectileID.Count, 40, 60);
		if (all || Spec.Contains("item")) Add('i', ItemID.Count, 100, 20);
		LastTick = t;
	}

	internal static void Tick(long t)
	{
		if (!On || t < FirstTick) return;
		if (_batches == null) Plan();
		if (t > LastTick) return;
		while (_current + 1 < _batches.Count && _batches[_current + 1].Start <= t)
		{
			Clear();
			_current++;
			Spawn(_batches[_current]);
		}
		if (t == LastTick) Clear();
	}

	private static void Clear()
	{
		if (_current < 0) return;
		Batch b = _batches[_current];
		foreach (int i in _spawned)
		{
			if (b.Kind == 'n' && i < Main.npc.Length) { Main.npc[i].active = false; }
			else if (b.Kind == 'p' && i < Main.projectile.Length) { Main.projectile[i].active = false; }
			else if (b.Kind == 'i' && i < Main.item.Length) { Main.item[i].TurnToAir(); }
		}
		_spawned.Clear();
	}

	private static void Spawn(Batch b)
	{
		int tx = Main.spawnTileX;
		int ty = Math.Max(60, (int)(Main.worldSurface * 0.25));
		float baseX = tx * 16f, baseY = ty * 16f;
		Player player = Main.player[SyntheticPlayer.Slot];
		// The synthetic player stands in the middle of the batch, so the NPCs and projectiles have a target.
		player.position = new Vector2(baseX, baseY + 200f);
		player.velocity = Vector2.Zero;
		if (b.Seed != 0) Main.rand = new Terraria.Utilities.UnifiedRandom(b.Seed);
		var source = new Terraria.DataStructures.EntitySource_DebugCommand();
		int n = 0;
		for (int type = b.From; type < b.To; type++, n++)
		{
			float x = baseX + (n - (b.To - b.From) / 2) * 56f;
			try
			{
				if (b.Kind == 'n')
				{
					int slot = NPC.NewNPC(source, (int)x, (int)baseY, type);
					if (slot >= 0 && slot < 200) _spawned.Add(slot);
				}
				else if (b.Kind == 'p')
				{
					int slot = Projectile.NewProjectile(source, x, baseY, (n % 3 - 1) * 1.5f, 2f, type, 10, 1f, SyntheticPlayer.Slot);
					if (slot >= 0 && slot < Main.projectile.Length) _spawned.Add(slot);
				}
				else
				{
					int slot = Item.NewItem(source, (int)x, (int)baseY, 16, 16, type, 1, true);
					if (slot >= 0 && slot < Main.item.Length) _spawned.Add(slot);
				}
			}
			catch (Exception e)
			{
				Console.WriteLine("[LIGHT-SWEEP] spawn " + b.Kind + " " + type + " threw " + e.GetType().Name);
			}
		}
	}

	internal static void Report()
	{
		if (On) Console.WriteLine("[LIGHT-SWEEP] ticks " + FirstTick + ".." + LastTick + ", batches " + (_batches?.Count ?? 0) + ", recorder calls " + LightRecorder.Calls);
	}
}
