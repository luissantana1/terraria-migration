using System;
using System.Collections.Generic;
using System.Text;
using Terraria.DataStructures;

namespace Terraria.PortDiag;

// Plan 72, 10a.11 follow-up items 5 and 6 (no snapshot bump): the hover facts feed, a down-frame before the snapshot, kind u8 = 0x92.
// It carries the values the native hover tooltips read and the snapshot does not hold: the local player's manaSickReduction and
// manaHeat (the percent suffixes of buffs 94 and 396), per active NPC slot its townNPC flag and catchItem (hover rows and the hunter
// potion), and, when the local player's effective head, body and legs armour changed (and on the first tick), the armour set
// tooltip text of every set piece: the single-piece text (the grey line of an item that is not worn) and the worn text with its
// complete flag (Main.cs 21676-21715).
//
// Layout (little-endian; the payload follows a u32 length):
//   0  kind u8 0x92
//   1  version u8 1
//   2  flags u8 (bit 0: the set table follows the NPC rows)
//   3  manaSickReduction f32
//   7  manaHeat f32
//   11 NPC count u8, then per active NPC: slot u8, flags u8 (bit 0 townNPC), catchItem i16
//   then, with flag bit 0: piece count u16, per piece: item type u16, single text (u16 length, UTF-8), worn text (same), complete u8.
internal static class HoverFeed
{
	internal const byte Kind = 0x92;
	internal const byte Version = 1;
	private static int _setKey = int.MinValue;
	private static string _setLang;

	internal static byte[] Build()
	{
		int me = Math.Min(Math.Max(Main.myPlayer, 0), 254);
		Player p = Main.player[me];
		var b = new List<byte>(1024);
		b.Add(Kind);
		b.Add(Version);
		int head = Item_Type(p, 0), body = Item_Type(p, 1), legs = Item_Type(p, 2);
		int key = head * 1000003 ^ body * 7919 ^ legs;
		string lang = Terraria.Localization.Language.ActiveCulture.Name;
		bool sets = key != _setKey || lang != _setLang;
		b.Add((byte)(sets ? 1 : 0));
		PutF32(b, p.manaSickReduction);
		PutF32(b, p.manaHeat);
		int countAt = b.Count;
		b.Add(0);
		int n = 0;
		for (int i = 0; i < Main.npc.Length && n < 200; i++)
		{
			NPC npc = Main.npc[i];
			if (npc == null || !npc.active) continue;
			b.Add((byte)i);
			b.Add((byte)(npc.townNPC ? 1 : 0));
			int c = npc.catchItem;
			b.Add((byte)c); b.Add((byte)(c >> 8));
			n++;
		}
		b[countAt] = (byte)n;
		if (sets)
		{
			_setKey = key; _setLang = lang;
			var ctx = new ArmorSetBonus.QueryContext(p);
			int cnt = 0;
			int cntAt = b.Count;
			b.Add(0); b.Add(0);
			for (int t = 0; t < ArmorSetBonuses.SetsContaining.Length; t++)
			{
				ArmorSetBonus[] array = ArmorSetBonuses.SetsContaining[t];
				if (array == null || array.Length == 0) continue;
				ArmorSetBonus.QueryResult result = default;
				ArmorSetBonus best = null;
				foreach (ArmorSetBonus s in array)
				{
					if (best == null) best = s;
					ArmorSetBonus.QueryResult q = s.QueryCount(ctx);
					bool better = result.ItemsNeeded < q.ItemsNeeded || (result.ItemsNeeded == q.ItemsNeeded && result.ItemsFound < q.ItemsFound);
					if (better) { result = q; best = s; }
				}
				b.Add((byte)t); b.Add((byte)(t >> 8));
				PutStr(b, array[0].GetTooltipForSinglePiece(t));
				PutStr(b, best.GetTooltipForWornArmor(ctx, result));
				b.Add((byte)(result.Complete ? 1 : 0));
				cnt++;
			}
			b[cntAt] = (byte)cnt; b[cntAt + 1] = (byte)(cnt >> 8);
		}
		byte[] o = new byte[4 + b.Count];
		uint len = (uint)b.Count;
		o[0] = (byte)len; o[1] = (byte)(len >> 8); o[2] = (byte)(len >> 16); o[3] = (byte)(len >> 24);
		b.CopyTo(o, 4);
		return o;
	}

	private static int Item_Type(Player p, int slot)
	{
		Item it = p.GetEffectiveArmor(slot);
		return it == null ? 0 : it.type;
	}

	private static void PutF32(List<byte> b, float v)
	{
		b.AddRange(BitConverter.GetBytes(v));
	}

	private static void PutStr(List<byte> b, string s)
	{
		byte[] u = Encoding.UTF8.GetBytes(s ?? "");
		int n = Math.Min(u.Length, 0xFFFF);
		b.Add((byte)n); b.Add((byte)(n >> 8));
		for (int i = 0; i < n; i++) b.Add(u[i]);
	}
}
