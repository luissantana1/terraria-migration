using System;
using System.Collections.Generic;
using System.IO;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.ID;

namespace Terraria.PortDiag;

// Plan 72, 10b-12c: `TownRoomManager` over the native store (`terraria_rs` `town_rooms`), the only copy while `Live`. Vanilla has one manager,
// `WorldGen.TownManager`; the rewriter mode `town-smart-native` hooks its methods. The managed exceptions are kept (a type past `NPCID.Count`).
internal static unsafe class TownRoomsBridge
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_town_rooms(int op, int a, int b, int c, int d, int* output, int cap);
	private const int Range = -2;
	private static int _ready = -1;
	internal static long Calls;

	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				if (trs_town_rooms(0, NPCID.Count, 0, 0, 0, null, 0) != 0) throw new InvalidOperationException("town_rooms init");
				_ready = 1;
				Console.WriteLine("[TOWN-ROOMS] the town room manager runs natively");
			}
			catch (Exception e) { Console.WriteLine("[TOWN-ROOMS] native town rooms unavailable, stay managed: " + e.Message); }
			return _ready == 1;
		}
	}

	private static int Do(int op, int a = 0, int b = 0, int c = 0, int d = 0)
	{
		Calls++;
		int r = trs_town_rooms(op, a, b, c, d, null, 0);
		if (r == Range) throw new IndexOutOfRangeException();
		return r;
	}

	internal static void Clear() => Do(1);
	internal static void Set(int npc, int x, int y, bool mark) => Do(2, npc, x, y, mark ? 1 : 0);
	internal static void Kick(int npc, bool mark) => Do(3, npc, mark ? 1 : 0);
	internal static bool HasQuick(int npc) => Do(4, npc) != 0;
	internal static byte Household(NPC n) => (byte)Do(10, n.type, n.homeless ? 1 : 0);

	internal static bool Room(int npc, out Point p)
	{
		int* o = stackalloc int[2];
		o[0] = o[1] = 0;
		Calls++;
		int r = trs_town_rooms(5, npc, 0, 0, 0, o, 2);
		if (r == Range) throw new IndexOutOfRangeException();
		p = new Point(o[0], o[1]);
		return r == 1;
	}

	internal static void Occupants(Point p, List<int> list)
	{
		Calls++;
		int cap = Math.Max(1, trs_town_rooms(6, 0, 0, 0, 0, null, 0));
		int[] o = new int[cap];
		fixed (int* q = o)
		{
			int n = trs_town_rooms(8, p.X, p.Y, 0, 0, q, cap);
			for (int i = 0; i < n; i++) list.Add(o[i]);
		}
	}

	internal static (int npc, int x, int y)[] All()
	{
		var r = new (int, int, int)[trs_town_rooms(6, 0, 0, 0, 0, null, 0)];
		int* o = stackalloc int[3];
		for (int i = 0; i < r.Length; i++)
		{
			if (trs_town_rooms(7, i, 0, 0, 0, o, 3) != 1) throw new InvalidOperationException("town_rooms row " + i);
			r[i] = (o[0], o[1], o[2]);
		}
		return r;
	}

	internal static void Save(BinaryWriter w)
	{
		var all = All();
		w.Write(all.Length);
		foreach (var (npc, x, y) in all) { w.Write(npc); w.Write(x); w.Write(y); }
	}

	internal static void Load(BinaryReader r)
	{
		Clear();
		int n = r.ReadInt32();
		for (int i = 0; i < n; i++)
		{
			int npc = r.ReadInt32(), x = r.ReadInt32(), y = r.ReadInt32();
			Do(9, npc, x, y);
		}
	}

	internal static void Display()
	{
		foreach (var (npc, x, y) in All()) Dust.QuickDust(new Point(x, y), Main.hslToRgb((float)npc * 0.05f % 1f, 1f, 0.5f));
	}
}
