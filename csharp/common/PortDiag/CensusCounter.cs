using System;
using System.Collections.Generic;
using System.Diagnostics;

namespace Terraria.PortDiag;

// Plan 72, 10b-1 (live census): what still reaches managed code when the native live switches are on. TRS_CENSUS=1
// turns it on; unset, Hit returns at once and nothing changes. The table is printed once at process exit (ProcessExit,
// so an Environment.Exit writes it; a SIGKILL does not), one line per (family, id, sub) key:
//   [CENSUS] family=<f> id=<id> sub=<sub> count=<n>
// `sub` is -1 when the family has no second key. The analysis (plans/72 "10b-1 census") reads these lines.
internal static class CensusCounter
{
	internal static readonly bool On = PortDiagEnv.Get("TRS_CENSUS") == "1";
	private static readonly Dictionary<(string, long, long), long> _counts = new Dictionary<(string, long, long), long>();
	private static bool _registered;

	// Set by a pump loop before it executes a command: the native entry and phase that yielded it (entry * 1000 + phase),
	// or -1 when the loop does not know it. Read by Hit when the family asks for a site.
	internal static long Site = -1;

	// plan 72, 10b-1 follow-up: the sim phase index (SimHost.RunPhases sets it, -1 outside the phases). Tile writes and
	// Main.rand draws are counted against it. Only written when On.
	internal static int Origin = -1;

	// Tile setter (rewriter mode tile-census, server/Terraria/Tile.cs): one write to field `field` (0 type, 1 wall, 2 liquid,
	// 3 sTileHeader, 4 bTileHeader, 5 bTileHeader2, 6 bTileHeader3, 7 frameX, 8 frameY), counted by the phase.
	internal static void TileWrite(int field)
	{
		if (!On) return;
		Hit("tile.write", field, Origin);
	}

	// Main.rand draw (rewriter mode rand-census, server/Terraria/Utilities/UnifiedRandom.cs). The caller is found from the
	// stack: the first Terraria.PortDiag class that is not the census or the RNG bridge (the bridge or executor that asked
	// for the draw, or "managed" when a phase body drew directly), and the first managed method outside PortDiag.
	private static readonly Dictionary<string, long> _names = new Dictionary<string, long>();
	// Every draw is counted exactly by its phase (family rand.total, id = phase). The stack walk costs far more than the
	// draw, so it runs on one draw in SampleEvery; the named breakdown (bridge, draw, method) is that sample and the
	// analysis scales it by SampleEvery. A full stack walk on every draw made the 10b-1 follow-up run miss its cap.
	private const int SampleEvery = 16;
	private static long _drawSeq;
	internal static void RandDraw(string draw)
	{
		if (!On) return;
		Register();
		Hit("rand.total", Origin);
		if ((++_drawSeq) % SampleEvery != 0) return;
		string bridge = "managed", method = "?";
		bool haveMethod = false;
		var frames = new StackTrace(1, false).GetFrames();
		if (frames != null)
		{
			foreach (var f in frames)
			{
				var t = f.GetMethod()?.DeclaringType;
				if (t == null) continue;
				if (t.Name == "UnifiedRandom" || t.Name == "UnifiedRandomBridge" || t.Name == "CensusCounter" || t.Name == "SimHost") continue;
				bool portDiag = t.Namespace == "Terraria.PortDiag";
				if (portDiag && bridge == "managed") bridge = t.Name;
				else if (!portDiag && !haveMethod) { method = t.Name + "." + f.GetMethod().Name; haveMethod = true; }
				if (haveMethod && bridge != "managed") break;
			}
		}
		string key = "rand.draw phase=" + Origin + " bridge=" + bridge + " draw=" + draw + " method=" + method;
		_names.TryGetValue(key, out long n);
		_names[key] = n + 1;
	}

	private static void Register()
	{
		if (_registered) return;
		_registered = true;
		AppDomain.CurrentDomain.ProcessExit += (s, e) => Dump();
	}

	internal static void Hit(string family, long id, long sub = -1)
	{
		if (!On) return;
		Register();
		var key = (family, id, sub);
		_counts.TryGetValue(key, out long n);
		_counts[key] = n + 1;
	}

	// A command a native pump yields to the managed side (NpcCommandKind numbering, shared by the Player, NPC and item pumps):
	// the kind, and for the CALL, service and presentation kinds the id in Ints[0].
	internal static void Command(string family, ushort kind, int id, long site)
	{
		if (!On) return;
		Hit(family + ".kind", kind, site);
		if (kind == NpcCommandKind.Call) Hit(family + ".call", id, site);
		else if (kind == NpcCommandKind.Service) Hit(family + ".service", id, site);
		else if (kind == NpcCommandKind.Presentation) Hit(family + ".presentation", id, site);
	}

	internal static void Dump()
	{
		if (!On || (_counts.Count == 0 && _names.Count == 0)) return;
		var keys = new List<(string, long, long)>(_counts.Keys);
		keys.Sort();
		Console.WriteLine("[CENSUS] begin keys=" + keys.Count + " named=" + _names.Count + " sampleEvery=" + SampleEvery);
		foreach (var k in keys)
			Console.WriteLine("[CENSUS] family=" + k.Item1 + " id=" + k.Item2 + " sub=" + k.Item3 + " count=" + _counts[k]);
		var names = new List<string>(_names.Keys);
		names.Sort(StringComparer.Ordinal);
		foreach (var n in names)
			Console.WriteLine("[CENSUS] " + n + " count=" + _names[n]);
		Console.WriteLine("[CENSUS] end");
	}
}
