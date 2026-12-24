using System;
using System.Collections.Generic;
using System.Text;
using Terraria.Achievements;
using Terraria.GameContent.Bestiary;
using Terraria.GameContent.UI;
using Terraria.ID;

namespace Terraria.PortDiag;

// Plan 72, 10a.9 decision 2 (2026-12-19): the progress feed, a down-frame before the snapshot, kind u8 = 0x8D (ProgressKind). It
// carries what the client's menus and emote wheel need and the snapshot does not: the player emote bubbles (EmoteBubble.byID, the
// player anchors only), the achievement completion bits and the list (AchievementManager, `CreateAchievementsList` order), and the
// bestiary tracker per NPC type (kills, the nearby and chat flags). The journey power state is not in this frame yet (plan 72, owed).
//
// Layout (payload after the u32 length; all integers little-endian):
//   0  kind u8 0x8D
//   1  version u8 1
//   2  flags u8: bit 0 the achievement list follows; bit 1 bubbles were cut at 64; bit 2 the bestiary block follows (sent only when
//      it changed since the last one, so a client keeps its own copy otherwise). Other bits are zero.
//   3  zero u8
//   4  bubble count u16 (B, at most 64)
//   6  achievement count u16 (A, at most 1024)
//   8  bestiary rows u16 (N: 0 without the block, else NPCID.Count)
//   10 zero u16
//   12 B bubbles of 20 bytes: id i32, emote i32, lifeTime i32, lifeTimeStart i32, player index u8, three zero bytes.
//   then ceil(A / 8) achievement completion bytes (bit i of byte i / 8 is achievement i's IsCompleted, least bit first).
//   then, if flag bit 0: A list records: name length u8 (1 to 64), the name's ASCII bytes, category i8 (-1 is None), icon index i16,
//      has-tracker u8 (0 or 1).
//   then, if flag bit 2: N bestiary rows of 8 bytes: kills i32 (zero or more), flags u8 (bit 0 wasNearby, bit 1 chatWith), three
//      zero bytes. Row n is NPC type n.
internal static class ProgressFeed
{
	internal const byte ProgressKind = 0x8D;
	internal const byte Version = 1;
	internal const int HeaderBytes = 12;
	internal const int BubbleBytes = 20;
	internal const int BubbleCap = 64;
	internal const int AchievementCap = 1024;
	internal const int BestiaryRowBytes = 8;

	private static bool _listSent;
	private static int _listCount = -1;
	private static byte[] _lastBestiary;

	internal static byte[] Build()
	{
		var bubbles = new List<EmoteBubble>();
		bool cut = false;
		lock (EmoteBubble.byID)
		{
			foreach (EmoteBubble b in EmoteBubble.byID.Values)
			{
				if (b.anchor == null || b.anchor.type != WorldUIAnchor.AnchorType.Entity || !(b.anchor.entity is Player p) || p.whoAmI < 0 || p.whoAmI > 255)
				{
					continue;
				}
				if (bubbles.Count >= BubbleCap)
				{
					cut = true;
					break;
				}
				bubbles.Add(b);
			}
		}

		List<Achievement> achievements = Main.Achievements.CreateAchievementsList();
		int a = Math.Min(achievements.Count, AchievementCap);
		bool sendList = !_listSent || _listCount != a;
		byte[] bestiary = BuildBestiary(out bool changed);

		int size = HeaderBytes + bubbles.Count * BubbleBytes + (a + 7) / 8;
		if (sendList)
		{
			foreach (Achievement ach in achievements.GetRange(0, a))
			{
				size += 1 + Math.Min(NameBytes(ach.Name).Length, 64) + 1 + 2 + 1;
			}
		}
		if (changed)
		{
			size += bestiary.Length;
		}

		byte[] b2 = new byte[4 + size];
		uint len = (uint)size;
		b2[0] = (byte)len; b2[1] = (byte)(len >> 8); b2[2] = (byte)(len >> 16); b2[3] = (byte)(len >> 24);
		int at = 4;
		b2[at++] = ProgressKind;
		b2[at++] = Version;
		byte flags = 0;
		if (sendList) flags |= 1;
		if (cut) flags |= 2;
		if (changed) flags |= 4;
		b2[at++] = flags;
		b2[at++] = 0;
		PutU16(b2, ref at, bubbles.Count);
		PutU16(b2, ref at, a);
		PutU16(b2, ref at, changed ? bestiary.Length / BestiaryRowBytes : 0);
		PutU16(b2, ref at, 0);

		foreach (EmoteBubble bub in bubbles)
		{
			PutI32(b2, ref at, bub.ID);
			PutI32(b2, ref at, bub.emote);
			PutI32(b2, ref at, bub.lifeTime);
			PutI32(b2, ref at, bub.lifeTimeStart);
			b2[at++] = (byte)((Player)bub.anchor.entity).whoAmI;
			b2[at++] = 0;
			b2[at++] = 0;
			b2[at++] = 0;
		}

		for (int i = 0; i < (a + 7) / 8; i++)
		{
			byte bits = 0;
			for (int k = 0; k < 8 && i * 8 + k < a; k++)
			{
				if (achievements[i * 8 + k].IsCompleted) bits |= (byte)(1 << k);
			}
			b2[at++] = bits;
		}

		if (sendList)
		{
			for (int i = 0; i < a; i++)
			{
				Achievement ach = achievements[i];
				byte[] name = NameBytes(ach.Name);
				int nl = Math.Min(name.Length, 64);
				b2[at++] = (byte)nl;
				for (int k = 0; k < nl; k++) b2[at++] = name[k];
				b2[at++] = (byte)(sbyte)(int)ach.Category;
				int icon = Main.Achievements.GetIconIndex(ach.Name);
				PutU16(b2, ref at, icon < 0 ? 0 : Math.Min(icon, 0xFFFF));
				b2[at++] = (byte)(ach.HasTracker ? 1 : 0);
			}
			_listSent = true;
			_listCount = a;
		}

		if (changed)
		{
			Buffer.BlockCopy(bestiary, 0, b2, at, bestiary.Length);
			at += bestiary.Length;
		}
		return b2;
	}

	// Plan 72, 10a.9 decision 2: one row per NPC type, from the tracker (`BestiaryUnlocksTracker`) and a sample NPC of the type.
	private static byte[] BuildBestiary(out bool changed)
	{
		// Step 11f: the rows are made again only when the tracker changed (its sets only grow, a kill changes a count), and every
		// 64th time in any case. Three text lookups for each of 700 types took 0.7 ms a tick.
		long state = BestiaryState();
		if (state != 0 && _lastBestiary != null && state == _bestiaryState && (++_bestiarySkips & 63) != 0) { changed = false; return Array.Empty<byte>(); }
		_bestiaryState = state;
		int n = NPCID.Count;
		byte[] rows = new byte[n * BestiaryRowBytes];
		var tracker = Main.BestiaryTracker;
		if (tracker != null)
		{
			for (int type = 0; type < n; type++)
			{
				if (!ContentSamples.NpcsByNetId.TryGetValue(type, out NPC sample))
				{
					continue;
				}
				int kills = Math.Max(0, tracker.Kills.GetKillCount(sample));
				int at = type * BestiaryRowBytes;
				PutI32(rows, ref at, kills);
				rows[at++] = (byte)((tracker.Sights.GetWasNearbyBefore(sample) ? 1 : 0) | (tracker.Chats.GetWasChatWith(sample) ? 2 : 0));
			}
		}
		changed = _lastBestiary == null || !SameBytes(_lastBestiary, rows);
		if (changed)
		{
			_lastBestiary = rows;
		}
		return changed ? rows : Array.Empty<byte>();
	}

	private static long _bestiaryState;
	private static int _bestiarySkips;
	private static System.Reflection.FieldInfo _killsField, _nearField, _chatField;

	private static System.Reflection.FieldInfo Field(object owner, string name) => owner.GetType().GetField(name, System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.NonPublic);

	/// A number that changes when the bestiary tracker does; 0 when it cannot be read (the rows are then always made).
	private static long BestiaryState()
	{
		var tracker = Main.BestiaryTracker;
		if (tracker == null) return 0;
		_killsField ??= Field(tracker.Kills, "_killCountsByNpcId");
		_nearField ??= Field(tracker.Sights, "_wasNearPlayer");
		_chatField ??= Field(tracker.Chats, "_chattedWithPlayer");
		if (!(_killsField?.GetValue(tracker.Kills) is Dictionary<string, int> kills) || !(_nearField?.GetValue(tracker.Sights) is HashSet<string> near)
			|| !(_chatField?.GetValue(tracker.Chats) is HashSet<string> chat)) return 0;
		long h = System.Runtime.CompilerServices.RuntimeHelpers.GetHashCode(tracker);
		h = h * 1000003 + near.Count;
		h = h * 1000003 + chat.Count;
		foreach (KeyValuePair<string, int> k in kills) h = h * 1000003 + k.Value;
		h = h * 1000003 + kills.Count;
		return h == 0 ? 1 : h;
	}

	private static bool SameBytes(byte[] x, byte[] y)
	{
		if (x.Length != y.Length) return false;
		for (int i = 0; i < x.Length; i++)
		{
			if (x[i] != y[i]) return false;
		}
		return true;
	}

	// The names are ASCII (the keys of the achievements); anything else becomes '?'.
	private static byte[] NameBytes(string s)
	{
		var bytes = new byte[s.Length];
		for (int i = 0; i < s.Length; i++)
		{
			bytes[i] = s[i] < 0x80 ? (byte)s[i] : (byte)'?';
		}
		return bytes;
	}

	private static void PutU16(byte[] b, ref int at, int v)
	{
		b[at++] = (byte)v;
		b[at++] = (byte)(v >> 8);
	}

	private static void PutI32(byte[] b, ref int at, int v)
	{
		for (int k = 0; k < 4; k++) b[at++] = (byte)(v >> (8 * k));
	}
}
