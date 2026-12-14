// ABI 39 part 6b: the loot bags, fishing crates and the dev armor roll run natively (rust item/loot_native.rs,
// trs_loot_run). The rewriter (mode loot-live) puts `if (LootBridge.Live && LootBridge.Run(this, kind, arg)) return;` at
// the top of Player.OpenBossBag, OpenFishingCrate and TryGettingDevArmor. Run packs the player's rows, Main.rand and the
// flags, runs the native loot once (retrying only for a coin-tail NPC value), and on success applies the rows and the
// ordered effects: presentation as the managed pickup path does it, and each overflow spawn as the managed
// Item.RequestNewItem with Main.rand at the native state before its draws (the draws are checked afterwards).
// On any native refusal nothing was written, and Run returns false: the managed body runs for that call (counted).
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.UI;
using Terraria.ID;
using Terraria.Audio;
using Terraria.Utilities;

namespace Terraria.PortDiag;

[StructLayout(LayoutKind.Sequential, Pack = 1)]
internal unsafe struct NativeLootNpc
{
	internal int Npc;
	internal float Value;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativeLootInput
{
	internal int Kind, Arg;
	internal uint Flags;
	internal int NpcCount;
	internal NativeLootNpc* Npcs;
	internal int CachedLen;
	internal byte* Cached;
}

// Pack 4: the Rust row is repr(C) with i32 fields, so its size rounds up to 4 (740 bytes).
[StructLayout(LayoutKind.Sequential, Pack = 4)]
internal unsafe struct NativeLootEffectRow
{
	internal int Kind, A, B, C, D;
	internal NativeItemRecord Item;
	internal NativeNpcRng Before, After;
}

internal static unsafe class LootBridge
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_loot_layout(int* inputSize, int* rowSize);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_loot_run(NativeLootInput* input, NativeItemRecord* inv, int invLen, NativeItemRecord* bank, int bankLen, NativeNpcRng* rng, NativeLootEffectRow* effects, int cap, int* outCount, int* needNpc);

	internal const int KindBossBag = 0, KindFishingCrate = 1, KindDevArmor = 2;
	private const int StatusOk = 0, StatusNeedNpc = 1;
	private const int EffectSound = 1, EffectLog = 2, EffectPopup = 3, EffectNotify = 4, EffectLucyAxe = 5, EffectOverflow = 6;
	private const int EffectCap = 256;
	private const int MaxNpcRounds = 8;

	// Flags: the bits of rust loot_native.rs (LOOT_FLAG_*).
	private const uint FlagRemix = 1 << 0, FlagMaster = 1 << 1, FlagCrimson = 1 << 2, FlagExtraAccessory = 1 << 3, FlagTenth = 1 << 4,
		FlagSkyblockLow = 1 << 5, FlagMyPlayer = 1 << 6, FlagUseVoidBag = 1 << 7, FlagVoidVault = 1 << 8, FlagHalloween = 1 << 9, FlagXmas = 1 << 10;

	private static readonly bool LiveEnv = PortDiagEnv.Get("LOOT_LIVE") == "1";
	private static readonly bool SelfCheckEnv = PortDiagEnv.Get("LOOT_SELFCHECK") == "1";
	private static bool _layoutChecked;
	private static bool _layoutOk;
	private static bool _checking;
	private static bool _selfCheckDone;

	private static long _native, _managed, _failures, _needNpc, _overflows, _overflowMismatch, _selfCases, _selfBad;
	private static NativeLootEffectRow[] _effects;

	/// Called once at startup (from ItemBridge.StartupOnce): the layout check, and the self-check under LOOT_SELFCHECK=1
	/// (it does not depend on a bag being opened: the census never reaches the hook).
	internal static void StartupOnce()
	{
		if (!_layoutChecked) CheckLayout();
		if (SelfCheckEnv && !_selfCheckDone && _layoutOk) RunSelfCheck();
	}

	/// The rewriter's guard: the native route is on for this call (LOOT_LIVE=1, not inside the self-check).
	internal static bool Live => LiveEnv && !_checking;

	/// The hook: runs the loot natively and applies it. False when nothing was written (the managed body runs).
	internal static bool Run(Player p, int kind, int arg)
	{
		if (!_layoutChecked) CheckLayout();
		if (!_layoutOk || p == null) { _managed++; return false; }
		if (SelfCheckEnv && !_selfCheckDone) RunSelfCheck();
		if (!RunNative(p, kind, arg, apply: true)) { _managed++; return false; }
		_native++;
		return true;
	}

	private static void CheckLayout()
	{
		_layoutChecked = true;
		int inputSize, rowSize;
		if (trs_loot_layout(&inputSize, &rowSize) != 0) { Console.WriteLine("[LOOT] layout export failed: loot route off"); return; }
		int managedInput = sizeof(NativeLootInput), managedRow = sizeof(NativeLootEffectRow);
		_layoutOk = inputSize == managedInput && rowSize == managedRow;
		if (!_layoutOk) Console.WriteLine("[LOOT] layout mismatch (rust " + inputSize + "/" + rowSize + ", managed " + managedInput + "/" + managedRow + "): loot route off");
		_effects = new NativeLootEffectRow[EffectCap];
	}

	/// Packs, runs and (when `apply`) applies one loot call. False on any refusal, with nothing written.
	private static bool RunNative(Player p, int kind, int arg, bool apply)
	{
		int invLen = p.inventory.Length;
		int bankLen = p.bank4.item.Length;
		var before = new NativeItemRecord[invLen + bankLen];
		var work = new NativeItemRecord[invLen + bankLen];
		var npcs = new List<NativeLootNpc>();
		for (int i = 0; i < invLen; i++) PackRow(p.inventory, i, before, work);
		// Plan 70 8d2e part B: the bound player's void vault rows come from the native store (flushed first); an unbound
		// player (a scratch player of the loot queries) keeps the managed pack.
		int bankSlot = ChestBridge.SlotOf(p);
		bool nativeBank = bankSlot >= 0 && ChestBridge.On;
		if (nativeBank) ChestBridge.BeforeNative();
		for (int i = 0; i < bankLen; i++)
		{
			if (!nativeBank || !PackBankRowNative(bankSlot, i, before, work, invLen)) PackRow(p.bank4.item, i, before, work, invLen);
		}
		NativeNpcRng rng = NpcBridge.ReadRng();
		NativeNpcRng rngStart = rng;
		int[] cached = Item.cachedItemSpawnsByType;
		var cachedBytes = new byte[cached.Length];
		for (int i = 0; i < cached.Length; i++) cachedBytes[i] = (byte)(cached[i] != -1 ? 1 : 0);
		int status = -1, need = 0, count = 0;
		try
		{
			uint flags = PackFlags(p);
			int round = 0;
			while (true)
			{
				var list = npcs.ToArray();
				NativeLootInput input = default;
				input.Kind = kind;
				input.Arg = arg;
				input.Flags = flags;
				input.NpcCount = list.Length;
				input.CachedLen = cachedBytes.Length;
				NativeNpcRng roundRng = rngStart;
				fixed (NativeItemRecord* inv = work)
				fixed (NativeItemRecord* bank = &work[invLen])
				fixed (NativeLootNpc* npcPtr = list)
				fixed (byte* cachedPtr = cachedBytes)
				fixed (NativeLootEffectRow* effects = _effects)
				{
					input.Npcs = npcPtr;
					input.Cached = cachedPtr;
					// The run takes copies: `work` is rewritten from `before` for each round.
					for (int i = 0; i < work.Length; i++) work[i] = before[i];
					status = trs_loot_run(&input, inv, invLen, bank, bankLen, &roundRng, effects, EffectCap, &count, &need);
					if (status == StatusOk) rng = roundRng;
				}
				if (status != StatusNeedNpc) break;
				if (++round > MaxNpcRounds) { status = -1; break; }
				var npc = new NPC();
				npc.SetDefaults(need);
				npcs.Add(new NativeLootNpc { Npc = need, Value = npc.value });
				_needNpc++;
			}
		}
		catch (Exception e)
		{
			Console.WriteLine("[LOOT] native run threw: " + e.GetType().Name + ": " + e.Message + " (managed for this call)");
			_failures++;
			return false;
		}
		if (status != StatusOk)
		{
			// A refusal (fault, cap, a bad input) is the managed fallback; it is counted as a failure in the census.
			_failures++;
			Console.WriteLine("[LOOT] native refused kind " + kind + " arg " + arg + " (status " + status + "): managed for this call");
			return false;
		}
		if (!apply) return true;
		ApplyRows(p, before, work, invLen);
		for (int k = 0; k < count; k++) ApplyEffect(p, ref _effects[k]);
		NpcBridge.WriteRng(ref rng);
		return true;
	}

	/// Plan 70 8d2e part B: row `i` of the bound player's bank4 from the native store. An absent row packs as a new Item, as
	/// PackRow does. False when the store has no such row (the caller packs managed).
	private static unsafe bool PackBankRowNative(int slot, int i, NativeItemRecord[] before, NativeItemRecord[] work, int offset)
	{
		NativeItemRecord rec;
		byte present;
		if (ChestBridge.trs_chest_get_item(ChestBridge.BankKey(slot, 3), i, &rec, &present) != 0) return false;
		if (present == 0) ItemRecordBridge.Pack(new Item(), ref rec);
		before[offset + i] = rec;
		work[offset + i] = rec;
		return true;
	}

	private static void PackRow(Item[] items, int i, NativeItemRecord[] before, NativeItemRecord[] work, int offset = 0)
	{
		var rec = new NativeItemRecord();
		ItemRecordBridge.Pack(items[i] ?? new Item(), ref rec);
		before[offset + i] = rec;
		work[offset + i] = rec;
	}

	private static uint PackFlags(Player p)
	{
		uint f = 0;
		if (Main.remixWorld) f |= FlagRemix;
		ItemDefaultsBridge.PushWorldConditions();
		if (Main.masterMode) f |= FlagMaster;
		if (WorldGen.crimson) f |= FlagCrimson;
		if (p.extraAccessory) f |= FlagExtraAccessory;
		if (Main.tenthAnniversaryWorld) f |= FlagTenth;
		if (WorldGen.Skyblock.lowTiles) f |= FlagSkyblockLow;
		if (Main.myPlayer == p.whoAmI) f |= FlagMyPlayer;
		if (p.useVoidBag()) f |= FlagUseVoidBag;
		if (p.IsVoidVaultEnabled) f |= FlagVoidVault;
		if (Main.halloween) f |= FlagHalloween;
		if (Main.xMas) f |= FlagXmas;
		return f;
	}

	/// The rows that changed are written back to their Item objects (the managed rows keep their identity).
	private static void ApplyRows(Player p, NativeItemRecord[] before, NativeItemRecord[] after, int invLen)
	{
		for (int i = 0; i < after.Length; i++)
		{
			if (SameRecord(before[i], after[i])) continue;
			Item item = i < invLen ? p.inventory[i] : p.bank4.item[i - invLen];
			var rec = after[i];
			ItemRecordBridge.Apply(item, ref rec);
		}
	}

	private static bool SameRngAt(NativeNpcRng a, NativeNpcRng b)
	{
		unsafe { return ItemBridge.SameRng(&a, &b); }
	}

	private static bool SameRecord(NativeItemRecord a, NativeItemRecord b)
	{
		byte* x = (byte*)&a, y = (byte*)&b;
		for (int i = 0; i < sizeof(NativeItemRecord); i++) if (x[i] != y[i]) return false;
		return true;
	}

	/// One effect, as the managed pickup path makes it (PlayerHurtCalls: PickupSound, PickupLog, PickupPopup, PickupNotify,
	/// PickupLucyAxe) or the managed overflow spawn (GetOrDropItem's Item.RequestNewItem).
	private static void ApplyEffect(Player p, ref NativeLootEffectRow row)
	{
		switch (row.Kind)
		{
			case EffectSound:
				SoundEngine.PlaySound(row.A);
				break;
			case EffectLog:
				Player.GetItemLogger.Add(row.A != 0 ? p.bank4.item : p.inventory, row.B, row.C, row.D);
				break;
			case EffectPopup:
			{
				Item it = new Item();
				ItemRecordBridge.Apply(it, ref row.Item);
				PopupText.NewText(row.C != 0 ? PopupTextContext.ItemPickupToVoidContainer : PopupTextContext.RegularItemPickup, it, p.Center, row.A, noStack: false, row.B != 0);
				break;
			}
			case EffectNotify:
			{
				Item it = new Item();
				ItemRecordBridge.Apply(it, ref row.Item);
				if (row.A != 0) AchievementsHelper.NotifyItemPickup(p, it, row.B);
				else AchievementsHelper.NotifyItemPickup(p, it);
				break;
			}
			case EffectLucyAxe:
				LucyAxeMessage.Create(LucyAxeMessage.MessageSource.PickedUp, p.Top, new Vector2(0f, -7f));
				break;
			case EffectOverflow:
			{
				_overflows++;
				NpcBridge.WriteRng(ref row.Before);
				Item it = new Item();
				ItemRecordBridge.Apply(it, ref row.Item);
				Item.RequestNewItem(p.GetItemSource_InventoryOverflow(), p.Center, it.type, it.stack, it.prefix, NewItemOwnership.ReserveForLocalPlayer);
				NativeNpcRng now = NpcBridge.ReadRng();
				bool same = SameRngAt(now, row.After);
				if (!same)
				{
					_overflowMismatch++;
					Console.WriteLine("[LOOT] overflow spawn drew a different Main.rand count than the native run (type " + it.type + ")");
				}
				break;
			}
			default:
				throw new InvalidOperationException("loot effect kind " + row.Kind);
		}
	}

	// ---------------------------------------------------------------------------------------------------------------
	// The self-check (LOOT_SELFCHECK=1): once, at the first call. Each case runs on two scratch players from the same
	// Main.rand state: managed (the pristine body, Live off) and native (the same apply). Items and the RNG must match.

	private static void RunSelfCheck()
	{
		_selfCheckDone = true;
		_checking = true;
		try
		{
			NativeNpcRng saved = NpcBridge.ReadRng();
			var cases = new List<(int kind, int arg)>();
			foreach (int bag in new[] { 3318, 3322, 3330, 3860, 4782, 4957, 5111 }) cases.Add((KindBossBag, bag));
			foreach (int crate in new[] { 2334, 3979, 3986 }) cases.Add((KindFishingCrate, crate));
			cases.Add((KindDevArmor, 0));
			foreach (var (kind, arg) in cases)
			{
				foreach (int seed in new[] { 7, 99 })
				{
					_selfCases++;
					Main.rand = new UnifiedRandom(seed);
					Player managed = ScratchPlayer();
					CallManaged(managed, kind, arg);
					string managedItems = Describe(managed);
					NativeNpcRng managedRng = NpcBridge.ReadRng();
					Main.rand = new UnifiedRandom(seed);
					Player native = ScratchPlayer();
					bool ran = RunNative(native, kind, arg, apply: true);
					string nativeItems = Describe(native);
					NativeNpcRng nativeRng = NpcBridge.ReadRng();
					bool rngSame;
					rngSame = SameRngAt(managedRng, nativeRng);
					bool ok = ran && managedItems == nativeItems && rngSame;
					if (!ok)
					{
						_selfBad++;
						Console.WriteLine("[LOOT] self-check MISMATCH kind=" + kind + " arg=" + arg + " seed=" + seed + " ran=" + ran + " rngSame=" + rngSame);
						Console.WriteLine("  managed: " + managedItems);
						Console.WriteLine("  native:  " + nativeItems);
					}
				}
			}
			NpcBridge.WriteRng(ref saved);
			Console.WriteLine("[LOOT] self-check " + (_selfBad == 0 ? "ok" : "FAILED") + ": cases=" + _selfCases + " failures=" + _selfBad);
		}
		finally { _checking = false; }
	}

	private static void CallManaged(Player p, int kind, int arg)
	{
		switch (kind)
		{
			case KindBossBag: p.OpenBossBag(arg); break;
			case KindFishingCrate: p.OpenFishingCrate(arg); break;
			default:
				var m = typeof(Player).GetMethod("TryGettingDevArmor", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance);
				m.Invoke(p, new object[] { p.GetItemSource_InventoryOverflow() });
				break;
		}
	}

	private static Player ScratchPlayer()
	{
		var p = new Player();
		for (int i = 0; i < p.inventory.Length; i++) p.inventory[i] ??= new Item();
		for (int i = 0; i < p.bank4.item.Length; i++) p.bank4.item[i] ??= new Item();
		return p;
	}

	private static string Describe(Player p)
	{
		var sb = new System.Text.StringBuilder();
		for (int i = 0; i < p.inventory.Length; i++)
		{
			Item it = p.inventory[i];
			if (it.type != 0 && it.stack > 0) sb.Append(i).Append(':').Append(it.type).Append('x').Append(it.stack).Append('p').Append(it.prefix).Append(' ');
		}
		return sb.ToString();
	}

	internal static void Report()
	{
		if (!LiveEnv && !SelfCheckEnv) return;
		Console.WriteLine("[LOOT] native=" + _native + " managed=" + _managed + " failures=" + _failures + " needNpc=" + _needNpc
			+ " overflows=" + _overflows + " overflowRngMismatch=" + _overflowMismatch);
	}
}
