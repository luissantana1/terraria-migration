using System;
using System.Collections.Generic;
using Terraria.Achievements;
using Terraria.GameContent.Creative;
using Terraria.ID;

namespace Terraria.PortDiag;

// Plan 72, 10a.9 part 3 item 1 and 2 (2026-12-19, no snapshot bump): the creative feed, a down-frame before the snapshot, kind u8 = 0x8E
// (CreativeKind). It carries the Journey power state the creative powers page needs (every power's on state, unlock, permission and
// slider value, for the local player's per-player powers) and the sacrifice research counts (the item research list, sent only when
// its bytes changed, so a client keeps its own copy otherwise). The power state is read from the host's CreativePowerManager.
//
// Layout (payload after the u32 length; all integers little-endian):
//   0  kind u8 0x8E
//   1  version u8 1
//   2  flags u8: bit 0 the journey world (Main.IsJourneyMode); bit 1 the sacrifice block follows. Other bits are zero.
//   3  local player index u8 (Main.myPlayer, at most 254): the per-player powers are read for this player
//   4  power count u16 (always 15: powers 0..14 in registration order, the power id is the index)
//   6  sacrifice entry count u16 (zero unless flag bit 1)
//   8  15 power records of 8 bytes: flags u8 (bit 0 on: a toggle's Enabled, or the local player's IsEnabledForPlayer; bit 1 unlocked),
//      permission u8 (CurrentPermissionLevel, 0 to 2), two zero bytes, value f32 (a slider's _sliderCurrentValueCache, or the local
//      player's cache for the per-player slider; 0 for buttons and toggles).
//   then the sacrifice slot, 8 bytes: item type i32 and stack i32 of Main.CreativeMenu.GetItemByIndex(0) (both 0 for air).
//   then, if flag bit 1: N sacrifice records of 12 bytes: item id u16 (net id), zero u16, amount have i32, amount needed i32 (the
//      catalog's cap, `TryGetSacrificeNumbers`). Only items with a catalog cap are listed, in item id order.
internal static class CreativeFeed
{
	internal const byte CreativeKind = 0x8E;
	internal const byte Version = 1;
	internal const int HeaderBytes = 8;
	internal const int PowerCount = 15;
	internal const int PowerRecordBytes = 8;
	internal const int SacrificeRecordBytes = 12;
		internal const int SlotBytes = 8;
		internal const int TrackerRecordBytes = 12;
		internal const int TrackerCap = 1024;
	internal const int SacrificeCap = 8192;

	private static byte[] _lastSacrifice;
	private static Terraria.GameContent.Creative.ItemsSacrificedUnlocksTracker _lastTracker;
	private static int _lastTrackerEdit, _sacrificeSkips;

	internal static byte[] Build()
	{
		int me = Math.Min(Math.Max(Main.myPlayer, 0), 254);
		byte[] powers = new byte[PowerCount * PowerRecordBytes];
		for (int id = 0; id < PowerCount; id++)
		{
			PowerRecord(id, me, powers, id * PowerRecordBytes);
		}

		byte[] trackers = BuildTrackers();
		byte[] sacrifice = BuildSacrifice(out bool changed);
		int n = changed ? sacrifice.Length / SacrificeRecordBytes : 0;

		int size = HeaderBytes + powers.Length + SlotBytes + 2 + trackers.Length + (changed ? sacrifice.Length : 0);
		byte[] b = new byte[4 + size];
		uint len = (uint)size;
		b[0] = (byte)len; b[1] = (byte)(len >> 8); b[2] = (byte)(len >> 16); b[3] = (byte)(len >> 24);
		int at = 4;
		b[at++] = CreativeKind;
		b[at++] = Version;
		byte flags = 0;
		if (Main.IsJourneyMode) flags |= 1;
		if (changed) flags |= 2;
		b[at++] = flags;
		b[at++] = (byte)me;
		PutU16(b, ref at, PowerCount);
		PutU16(b, ref at, n);
		Buffer.BlockCopy(powers, 0, b, at, powers.Length);
		at += powers.Length;
			// The sacrifice slot (`CreativeUI._itemSlotsForUI[0]`, read through GetItemByIndex): air is type 0 and stack 0.
			Item slot = Main.CreativeMenu.GetItemByIndex(0);
			int slotType = slot == null || slot.IsAir ? 0 : slot.type;
			int slotStack = slotType == 0 ? 0 : Math.Max(0, slot.stack);
			PutI32(b, ref at, slotType);
			PutI32(b, ref at, slotStack);
			// The achievement trackers (every tick): a count, then the records of the tracked achievements (see BuildTrackers).
			PutU16(b, ref at, trackers.Length / TrackerRecordBytes);
			Buffer.BlockCopy(trackers, 0, b, at, trackers.Length);
			at += trackers.Length;
		if (changed)
		{
			Buffer.BlockCopy(sacrifice, 0, b, at, sacrifice.Length);
		}
		return b;
	}

	// One power record (the order is the registration order of CreativePowerManager.Initialize).
	private static void PowerRecord(int id, int me, byte[] b, int at)
	{
		bool on = false;
		bool unlocked = false;
		float value = 0f;
		PowerPermissionLevel permission = PowerPermissionLevel.LockedForEveryone;
		switch (id)
		{
			case 0: { var p = Get<CreativePowers.FreezeTime>(); Shared(p, out on, out unlocked, out permission); break; }
			case 1: { var p = Get<CreativePowers.StartDayImmediately>(); Button(p, out unlocked, out permission); break; }
			case 2: { var p = Get<CreativePowers.StartNoonImmediately>(); Button(p, out unlocked, out permission); break; }
			case 3: { var p = Get<CreativePowers.StartNightImmediately>(); Button(p, out unlocked, out permission); break; }
			case 4: { var p = Get<CreativePowers.StartMidnightImmediately>(); Button(p, out unlocked, out permission); break; }
			case 5: { var p = Get<CreativePowers.GodmodePower>(); PerPlayer(p, me, out on, out unlocked, out permission); break; }
			case 6: { var p = Get<CreativePowers.ModifyWindDirectionAndStrength>(); Slider(p, out value, out unlocked, out permission); break; }
			case 7: { var p = Get<CreativePowers.ModifyRainPower>(); Slider(p, out value, out unlocked, out permission); break; }
			case 8: { var p = Get<CreativePowers.ModifyTimeRate>(); Slider(p, out value, out unlocked, out permission); break; }
			case 9: { var p = Get<CreativePowers.FreezeRainPower>(); Shared(p, out on, out unlocked, out permission); break; }
			case 10: { var p = Get<CreativePowers.FreezeWindDirectionAndStrength>(); Shared(p, out on, out unlocked, out permission); break; }
			case 11: { var p = Get<CreativePowers.FarPlacementRangePower>(); PerPlayer(p, me, out on, out unlocked, out permission); break; }
			case 12: { var p = Get<CreativePowers.DifficultySliderPower>(); Slider(p, out value, out unlocked, out permission); break; }
			case 13: { var p = Get<CreativePowers.StopBiomeSpreadPower>(); Shared(p, out on, out unlocked, out permission); break; }
			case 14: { var p = Get<CreativePowers.SpawnRateSliderPerPlayerPower>(); PerPlayerSlider(p, me, out value, out unlocked, out permission); break; }
		}
		b[at] = (byte)((on ? 1 : 0) | (unlocked ? 2 : 0));
		b[at + 1] = (byte)permission;
		b[at + 2] = 0;
		b[at + 3] = 0;
		byte[] vb = BitConverter.GetBytes(value);
		Buffer.BlockCopy(vb, 0, b, at + 4, 4);
	}

	private static T Get<T>() where T : class, ICreativePower
	{
		return CreativePowerManager.Instance.GetPower<T>();
	}

	private static void Shared(CreativePowers.ASharedTogglePower p, out bool on, out bool unlocked, out PowerPermissionLevel permission)
	{
		on = p != null && p.Enabled;
		unlocked = p != null && p.GetIsUnlocked();
		permission = p == null ? PowerPermissionLevel.LockedForEveryone : p.CurrentPermissionLevel;
	}

	private static void Button(CreativePowers.ASharedButtonPower p, out bool unlocked, out PowerPermissionLevel permission)
	{
		unlocked = p != null && p.GetIsUnlocked();
		permission = p == null ? PowerPermissionLevel.LockedForEveryone : p.CurrentPermissionLevel;
	}

	private static void PerPlayer(CreativePowers.APerPlayerTogglePower p, int me, out bool on, out bool unlocked, out PowerPermissionLevel permission)
	{
		on = p != null && p.IsEnabledForPlayer(me);
		unlocked = p != null && p.GetIsUnlocked();
		permission = p == null ? PowerPermissionLevel.LockedForEveryone : p.CurrentPermissionLevel;
	}

	private static void Slider(CreativePowers.ASharedSliderPower p, out float value, out bool unlocked, out PowerPermissionLevel permission)
	{
		value = p == null ? 0f : p._sliderCurrentValueCache;
		unlocked = p != null && p.GetIsUnlocked();
		permission = p == null ? PowerPermissionLevel.LockedForEveryone : p.CurrentPermissionLevel;
	}

	private static void PerPlayerSlider(CreativePowers.APerPlayerSliderPower p, int me, out float value, out bool unlocked, out PowerPermissionLevel permission)
	{
		value = p == null || me >= p._cachePerPlayer.Length ? 0f : p._cachePerPlayer[me];
		unlocked = p != null && p.GetIsUnlocked();
		permission = p == null ? PowerPermissionLevel.LockedForEveryone : p.CurrentPermissionLevel;
	}

	// Plan 72, 10a.9 part 3 item 4 (achievement tracker bars): the tracker values of the tracked achievements, every tick. The index is
	// the position in `CreateAchievementsList` (the list the progress feed sends). Kind 0 is an int tracker (`AchievementTracker<int>`),
	// kind 1 a float tracker (the value and the max are the f32 bits).
	private static byte[] BuildTrackers()
	{
		var rows = new List<byte>();
		List<Achievement> list = Main.Achievements.CreateAchievementsList();
		int count = 0;
		for (int i = 0; i < list.Count && count < TrackerCap && i <= 0xFFFF; i++)
		{
			Achievement a = list[i];
			if (!a.HasTracker)
			{
				continue;
			}
			IAchievementTracker t = a.GetTracker();
			if (t == null)
			{
				continue;
			}
			rows.Add((byte)i);
			rows.Add((byte)(i >> 8));
			if (t.GetTrackerType() == TrackerType.Int)
			{
				var it = (AchievementTracker<int>)t;
				rows.Add(0);
				rows.Add(0);
				PutI32List(rows, it.Value);
				PutI32List(rows, it.MaxValue);
			}
			else
			{
				var ft = (AchievementTracker<float>)t;
				rows.Add(1);
				rows.Add(0);
				PutI32List(rows, FloatBits(ft.Value));
				PutI32List(rows, FloatBits(ft.MaxValue));
			}
			count++;
		}
		return rows.ToArray();
	}

	// The research counts of every item with a catalog cap (the sacrifice tracker, `TryGetSacrificeNumbers`), in item id order.
	private static byte[] BuildSacrifice(out bool changed)
	{
		var tracker = Main.LocalPlayerCreativeTracker;
		var sacrifices = tracker == null ? null : tracker.ItemSacrifices;
		// Step 11-0: the tracker counts its edits, so an unedited one is not walked again (it asks two dictionaries per item type). A load
		// does not count as an edit, so the walk still runs once a second.
		if (_lastSacrifice != null && ReferenceEquals(sacrifices, _lastTracker) && (sacrifices == null || sacrifices.LastEditId == _lastTrackerEdit) && ++_sacrificeSkips < 60)
		{
			changed = false;
			return Array.Empty<byte>();
		}
		_sacrificeSkips = 0;
		_lastTracker = sacrifices;
		_lastTrackerEdit = sacrifices == null ? 0 : sacrifices.LastEditId;
		var rows = new List<byte>();
		int count = 0;
		if (tracker != null)
		{
			for (int item = 0; item < ItemID.Count && count < SacrificeCap; item++)
			{
				if (!tracker.ItemSacrifices.TryGetSacrificeNumbers(item, out int have, out int needed) || needed <= 0)
				{
					continue;
				}
				rows.Add((byte)item);
				rows.Add((byte)(item >> 8));
				rows.Add(0);
				rows.Add(0);
				PutI32List(rows, Math.Max(0, have));
				PutI32List(rows, needed);
				count++;
			}
		}
		byte[] bytes = rows.ToArray();
		changed = _lastSacrifice == null || !SameBytes(_lastSacrifice, bytes);
		if (changed)
		{
			_lastSacrifice = bytes;
		}
		return changed ? bytes : Array.Empty<byte>();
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

	private static int FloatBits(float f)
	{
		return BitConverter.ToInt32(BitConverter.GetBytes(f), 0);
	}

	private static void PutI32List(List<byte> l, int v)
	{
		for (int k = 0; k < 4; k++) l.Add((byte)(v >> (8 * k)));
	}

	private static void PutI32(byte[] b, ref int at, int v)
	{
		for (int k = 0; k < 4; k++) b[at++] = (byte)(v >> (8 * k));
	}

	private static void PutU16(byte[] b, ref int at, int v)
	{
		b[at++] = (byte)v;
		b[at++] = (byte)(v >> 8);
	}
}
