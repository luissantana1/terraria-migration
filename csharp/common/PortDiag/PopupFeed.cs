using System;
using System.Collections.Generic;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria.GameContent;

namespace Terraria.PortDiag;

// Plan 72, 10a.7 item 2 (popups, decision 2026-12-18 "the side block with the sim's event queue", no bump): the host's
// PopupText.NewText returns early under netMode 2 (no fonts, no popup state). The rewriter's `popup-feed` mode puts a call
// before that check in each of the three overloads (server/Terraria/PopupText.cs, host/Terraria/PopupText.cs): the sim still
// returns -1 as before, the call only records the arguments. Each tick the host drains the queue into one down-frame (kind
// 0x86, before the snapshot). The client measures the text with its fonts and runs the vanilla NewText, Update and draw.
//
// Frame (u32 length, then the payload): kind u8 0x86; count u16 (records sent); dropped u16 (records over ChunkMax this tick);
// then `count` records. Each record: type u8 (1 Advanced, 2 Npc, 3 Item), position x and y as f32 (LE), then the type's fields:
//   Advanced: text (u16 units, at most TextUnits, then the UTF-16 units), velocity x, y f32, colour r, g, b, a u8 x4,
//             duration i32.
//   Npc:      context i32 (PopupTextContext), npcNetID i32, stay5 u8, name (u16 units + UTF-16 units; Lang.GetNPCNameValue).
//   Achievement (type 4, plan 72, 10a.7 follow-up item 1): position 0, 0 (unused); the achievement's name (text, Achievement.Name,
//             the key), its title (text, Achievement.FriendlyName.Value), then its icon index i32 (Main.Achievements.GetIconIndex). Recorded by the achievement
//             event on the linked scope only (LinkedLocal.AchievementsOn); the client shows the card (vanilla AchievementUnlockedPopup).
//   Item:     context i32, stack i32, noStack u8, longText u8, item type i32, rare i32, expert u8, width i32, height i32,
//             hasName u8, name (u16 + units; Item.Name), affix name (u16 + units; AffixName() with the stack not included),
//             colour r, g, b, a u8 x4 (Item.GetPopupRarityColor of the effect's rarity), effect style u8 (PopupEffectStyle),
//             effect intensity i32.
// Bounds: ChunkMax records per tick (the rest are counted in `dropped`), TextUnits units per text. Worst case about
// 8 + ChunkMax x (1 + 8 + 4 + 2 * TextUnits * 2 + 40): under 64 KB at ChunkMax 64 and TextUnits 256.
internal static class PopupFeed
{
	internal const byte PopupKind = 0x86;
	internal const int ChunkMax = 64;
	internal const int TextUnits = 256;
	internal const byte TypeAdvanced = 1, TypeNpc = 2, TypeItem = 3, TypeAchievement = 4;

	private static readonly object Gate = new object();
	private static readonly List<byte[]> Records = new List<byte[]>();
	private static int _dropped;

	// The three overloads. Each only records; the sim's own return value is unchanged.
	public static void NewAdvanced(AdvancedPopupRequest request, Vector2 position)
	{
		var w = new Writer(TypeAdvanced);
		w.Float(position.X); w.Float(position.Y);
		w.Text(request.Text);
		w.Float(request.Velocity.X); w.Float(request.Velocity.Y);
		w.Byte(request.Color.R); w.Byte(request.Color.G); w.Byte(request.Color.B); w.Byte(request.Color.A);
		w.Int(request.DurationInFrames);
		Add(w.Bytes());
	}

	public static void NewNpc(PopupTextContext context, int npcNetID, Vector2 position, bool stay5TimesLonger)
	{
		var w = new Writer(TypeNpc);
		w.Float(position.X); w.Float(position.Y);
		w.Int((int)context);
		w.Int(npcNetID);
		w.Byte(stay5TimesLonger ? (byte)1 : (byte)0);
		// Lang.GetNPCNameValue is the text NPC.TypeName returns; NPC.SetDefaults is not run here (it draws Main.rand).
		w.Text(npcNetID > 0 ? Lang.GetNPCNameValue(npcNetID) : "");
		Add(w.Bytes());
	}

	public static void NewItem(PopupTextContext context, Item newItem, Vector2 position, int stack, bool noStack, bool longText)
	{
		CraftingEffectDetails effect = CraftingEffects.GetEffectDetails(newItem);
		Color colour = Item.GetPopupRarityColor(effect.Rarity);
		var w = new Writer(TypeItem);
		w.Float(position.X); w.Float(position.Y);
		w.Int((int)context);
		w.Int(stack);
		w.Byte(noStack ? (byte)1 : (byte)0);
		w.Byte(longText ? (byte)1 : (byte)0);
		w.Int(newItem.type);
		w.Int(newItem.rare);
		w.Byte(newItem.expert ? (byte)1 : (byte)0);
		w.Int(newItem.width);
		w.Int(newItem.height);
		string name = newItem.Name;
		w.Byte(name != null ? (byte)1 : (byte)0);
		w.Text(name ?? "");
		w.Text(name != null ? newItem.AffixName() : "");
		w.Byte(colour.R); w.Byte(colour.G); w.Byte(colour.B); w.Byte(colour.A);
		w.Byte((byte)effect.Style);
		w.Int(effect.Intensity);
		Add(w.Bytes());
	}

	// Achievement completed (the handler of `AchievementManager.OnAchievementCompleted` on the linked host). Vanilla's
	// `AchievementUnlockedPopup` reads the same two facts: the title (`FriendlyName.Value`) and the icon index (`GetIconIndex`).
	public static void NewAchievement(Terraria.Achievements.Achievement achievement)
	{
		var w = new Writer(TypeAchievement);
		w.Float(0f); w.Float(0f);
		w.Text(achievement.Name);
		w.Text(achievement.FriendlyName.Value);
		w.Int(Main.Achievements.GetIconIndex(achievement.Name));
		Add(w.Bytes());
	}

	private static void Add(byte[] record)
	{
		lock (Gate)
		{
			if (Records.Count < ChunkMax) Records.Add(record);
			else _dropped++;
		}
	}

	// The down-frame of this tick (drains the queue). Always sent (a count of 0 when nothing was recorded).
	internal static byte[] Build()
	{
		List<byte[]> take;
		int dropped;
		lock (Gate)
		{
			take = new List<byte[]>(Records);
			dropped = _dropped;
			Records.Clear();
			_dropped = 0;
		}
		int payload = 1 + 2 + 2;
		foreach (byte[] r in take) payload += r.Length;
		byte[] b = new byte[4 + payload];
		uint len = (uint)payload;
		b[0] = (byte)len; b[1] = (byte)(len >> 8); b[2] = (byte)(len >> 16); b[3] = (byte)(len >> 24);
		b[4] = PopupKind;
		b[5] = (byte)take.Count; b[6] = (byte)(take.Count >> 8);
		b[7] = (byte)dropped; b[8] = (byte)(dropped >> 8);
		int at = 9;
		foreach (byte[] r in take) { Buffer.BlockCopy(r, 0, b, at, r.Length); at += r.Length; }
		return b;
	}

	private sealed class Writer
	{
		private readonly List<byte> _b = new List<byte>();

		public Writer(byte type) { _b.Add(type); }

		public void Byte(byte v) { _b.Add(v); }

		public void Int(int v) { for (int k = 0; k < 4; k++) _b.Add((byte)(v >> (8 * k))); }

		public void Float(float v) { Int(BitConverter.SingleToInt32Bits(v)); }

		// u16 unit count (at most TextUnits), then the UTF-16 units little-endian.
		public void Text(string s)
		{
			s = s ?? "";
			int units = Math.Min(s.Length, TextUnits);
			_b.Add((byte)units); _b.Add((byte)(units >> 8));
			for (int u = 0; u < units; u++) { char ch = s[u]; _b.Add((byte)ch); _b.Add((byte)(ch >> 8)); }
		}

		public byte[] Bytes() { return _b.ToArray(); }
	}
}
