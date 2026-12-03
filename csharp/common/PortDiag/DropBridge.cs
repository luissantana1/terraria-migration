// ABI 40 part 2b (plans/59 D7): the NPC drop resolver runs natively (rust item/drop_native.rs, trs_drop_resolve). The
// rewriter (mode drops-live) replaces the resolver call in NPC.NPCLoot_DropItems with
// `if (!(DropBridge.Live && DropBridge.Run(info))) Main.ItemDropSolver.TryDropping(info);`. Run packs the NPC, the
// player, the world statics and the lists into one DropContextC, runs the native resolver from Main.rand's state, and on
// success writes Main.rand and applies the ordered effects: each spawn as the managed Item.NewItem (with the native
// velocity, so NewItem draws nothing itself), ModifyItemDropFromNPC for the shared and per-player spawns, MakeInstanced for
// the local-per-client spawns, a merge into cachedItemSpawnsByType, and npc.value = 0. On any native refusal nothing was
// written and Run returns false: the managed resolver runs for that NPC (counted).
// DROPS_SWEEP=1 (at startup): every NPC net id x three difficulties x three seeds x four world-flag sets, managed on a
// scratch NPC against native from the same Main.rand state; spawned (type, stack, order), merges and the final RNG are
// compared. The world statics are set for each set and restored afterwards.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.DataStructures;
using Terraria.GameContent.ItemDropRules;
using Terraria.GameContent;
using Terraria.ID;
using Terraria.Localization;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// The Rust #[repr(C)] mirrors (drop_native.rs). Field order and types are the layout; trs_drop_layout checks the sizes.
[StructLayout(LayoutKind.Sequential)]
internal struct NativeDropNpc
{
	internal int NetId, Kind;
	internal float Value;
	internal int LifeMax, Damage, Defense;
	internal float PosX, PosY, CenterX;
	internal int Width, Height;
	internal float Ai1;
	internal uint Flags;
	internal int StatueItem;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeDropPlayer
{
	internal float Luck, CenterX, CenterY;
	internal uint Flags;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeDropWorld
{
	internal uint Flags;
	internal int WaveNumber;
	internal double WorldSurface, RockLayer;
	internal int UnderworldLayer, MaxTilesX, MaxTilesY;
	internal float MoneyMult, DamageMult;
	internal int ActivePlayers, NetMode, ItemCount;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeDropSlot
{
	internal uint Active;
	internal float CenterX, CenterY;
	internal uint Interacting;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativeDropContext
{
	internal NativeDropNpc Npc;
	internal NativeDropPlayer Player;
	internal NativeDropWorld World;
	internal uint IsInSimulation, IsExpert, IsMaster;
	internal byte* GivenName;
	internal NativeDropSlot* Players;
	internal int PlayersLen;
	internal int* NoGravity;
	internal int NoGravityLen;
	internal int* Cached;
	internal int CachedLen;
	internal int* NetIdTypes;
	internal int NetIdTypesLen;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeDropEffectRow
{
	internal int Kind, Item, Stack;
	internal float X, Y, VelX, VelY;
	internal int OwnerKind, A, Prefix;
}

internal static unsafe class DropBridge
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_drop_layout(int* ctxSize, int* rowSize);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_drop_resolve(NativeDropContext* ctx, NativeNpcRng* rng, NativeDropEffectRow* effects, int cap, int* outCount, int* fault);

	private const int CodeOk = 0;
	private const int EffectSpawn = 1, EffectMerged = 2, EffectClearValue = 3;
	private const int OwnerLocalPerClient = 1;
	private const int RowCap = 256;

	// Flags: the bits of rust drop_rules.rs (W_*, NPC_*, PLAYER_*).
	private const uint WHardmode = 1 << 0, WExpert = 1 << 1, WMaster = 1 << 2, WHalloween = 1 << 3, WXmas = 1 << 4, WSnowMoon = 1 << 5,
		WPumpkinMoon = 1 << 6, WDayTime = 1 << 7, WBloodMoon = 1 << 8, WRemix = 1 << 9, WTenth = 1 << 10, WDontStarve = 1 << 11,
		WSkyblockLow = 1 << 12, WSkyblockNoAltars = 1 << 13, WCrimson = 1 << 14, WDownedEye = 1 << 15, WDownedBoss3 = 1 << 16,
		WDownedPlantera = 1 << 17, WDownedMech1 = 1 << 18, WDownedMech2 = 1 << 19, WDownedMech3 = 1 << 20, WDownedMechAny = 1 << 21,
		WWindy = 1 << 22, WMechdusa = 1 << 23, WExtraGel = 1 << 24, WAliveRetinazer = 1 << 25, WAliveSpazmatism = 1 << 26,
		WAlivePrime = 1 << 27, WAliveDestroyer = 1 << 28;
	private const uint NpcFriendly = 1 << 0, NpcBoss = 1 << 1, NpcHasPlayerTarget = 1 << 2, NpcSpawnedFromStatue = 1 << 3,
		NpcNoKeysOrSouls = 1 << 4, NpcSlimeCanContain = 1 << 5, NpcRedHat = 1 << 6, NpcEmpressEnraged = 1 << 7;
	private const uint PlayerCorrupt = 1 << 0, PlayerCrimson = 1 << 1, PlayerHallow = 1 << 2, PlayerJungle = 1 << 3, PlayerDungeon = 1 << 4,
		PlayerSnow = 1 << 5, PlayerBeach = 1 << 6, PlayerDesert = 1 << 7, PlayerHas1786 = 1 << 8;

	private static readonly string[] NamedNpcKeys = { "GuideNames.Andrew", "PainterNames.Jim", "SteampunkerNames.Whitney" };

	private static readonly bool LiveEnv = PortDiagEnv.Get("DROPS_LIVE") == "1";
	private static readonly bool SweepEnv = PortDiagEnv.Get("DROPS_SWEEP") == "1";
	private static bool _layoutChecked, _layoutOk, _checking, _sweepDone;
	private static long _native, _managed, _failures, _spawns, _merges, _sweepCases, _sweepMismatch;
	// Main.Difficulty is read-only; the sweep sets its override (Main._gameModeDifficultyOverride) and restores it.
	private static readonly FieldInfo DifficultyOverride = typeof(Main).GetField("_gameModeDifficultyOverride", BindingFlags.NonPublic | BindingFlags.Static);
	private static bool _difficultyWarned;
	private static readonly SortedDictionary<string, int> _sweepTags = new SortedDictionary<string, int>();
	private static readonly HashSet<int> _sweepNetIds = new HashSet<int>();
	private static readonly NativeDropEffectRow[] _rows = new NativeDropEffectRow[RowCap];

	/// Called once at startup (from ItemBridge.StartupOnce): the layout check, and the sweep under DROPS_SWEEP=1.
	internal static void StartupOnce()
	{
		if (!_layoutChecked) CheckLayout();
		if (SweepEnv && !_sweepDone && _layoutOk) RunSweep();
	}

	/// The rewriter's guard: the native route is on for this call (DROPS_LIVE=1, not inside the sweep).
	internal static bool Live => LiveEnv && !_checking;

	private static void CheckLayout()
	{
		_layoutChecked = true;
		int ctxSize, rowSize;
		if (trs_drop_layout(&ctxSize, &rowSize) != 0) { Console.WriteLine("[DROPS] layout export failed: drop route off"); return; }
		_layoutOk = ctxSize == sizeof(NativeDropContext) && rowSize == sizeof(NativeDropEffectRow);
		if (!_layoutOk) Console.WriteLine("[DROPS] layout mismatch (rust " + ctxSize + "/" + rowSize + ", managed " + sizeof(NativeDropContext) + "/" + sizeof(NativeDropEffectRow) + "): drop route off");
	}

	/// The hook: resolves the drops natively and applies them. False when nothing was written (the managed resolver runs).
	internal static bool Run(DropAttemptInfo info)
	{
		if (!_layoutChecked) CheckLayout();
		if (!_layoutOk || info.npc == null || info.player == null || !ReferenceEquals(info.rng, Main.rand)) { _managed++; return false; }
		NativeNpcRng rng = NpcBridge.ReadRng();
		int count = 0, fault = 0, code;
		try
		{
			fixed (NativeDropEffectRow* rows = _rows)
			{
				code = Resolve(info, &rng, rows, &count, &fault);
			}
		}
		catch (Exception e)
		{
			Console.WriteLine("[DROPS] native resolve threw: " + e.GetType().Name + ": " + e.Message + " (managed for this NPC)");
			_failures++;
			_managed++;
			return false;
		}
		if (code != CodeOk)
		{
			// Nothing was written (the export writes the RNG only on success). The managed resolver runs for this NPC.
			_failures++;
			_managed++;
			Console.WriteLine("[DROPS] native refused net " + info.npc.netID + " (code " + code + ", fault " + fault + "): managed for this NPC");
			return false;
		}
		NpcBridge.WriteRng(ref rng);
		fixed (NativeDropEffectRow* rows = _rows) ApplyEffects(info, rows, count);
		_native++;
		return true;
	}

	/// Packs the context and calls the export. The lists are pinned for the call.
	private static unsafe int Resolve(DropAttemptInfo info, NativeNpcRng* rng, NativeDropEffectRow* rows, int* count, int* fault)
	{
		NPC npc = info.npc;
		Player p = info.player;
		var slots = new NativeDropSlot[Main.player.Length];
		for (int i = 0; i < Main.player.Length; i++)
		{
			Player mp = Main.player[i];
			bool active = mp != null && mp.active;
			slots[i] = new NativeDropSlot
			{
				Active = active ? 1u : 0u,
				CenterX = mp != null ? mp.Center.X : 0f,
				CenterY = mp != null ? mp.Center.Y : 0f,
				Interacting = i < npc.playerInteraction.Length && npc.playerInteraction[i] ? 1u : 0u,
			};
		}
		var noGravity = new List<int>();
		for (int t = 0; t < ItemID.Count; t++) if (ItemID.Sets.ItemNoGravity[t]) noGravity.Add(t);
		var cached = new List<int>();
		for (int t = 0; t < Item.cachedItemSpawnsByType.Length; t++) if (Item.cachedItemSpawnsByType[t] != -1) cached.Add(t);
		var pairs = new List<int>();
		foreach (var kv in ContentSamples.NpcsByNetId)
		{
			if (kv.Key >= 0) continue;
			pairs.Add(kv.Key);
			pairs.Add(kv.Value.type);
		}
		byte[] name = GivenNameKey(npc);
		var no = noGravity.ToArray();
		var ca = cached.ToArray();
		var pr = pairs.ToArray();

		NativeDropContext ctx = default;
		ctx.Npc = new NativeDropNpc
		{
			NetId = npc.netID,
			Kind = npc.type,
			Value = npc.value,
			LifeMax = npc.lifeMax,
			Damage = npc.damage,
			Defense = npc.defense,
			PosX = npc.position.X,
			PosY = npc.position.Y,
			CenterX = npc.Center.X,
			Width = npc.width,
			Height = npc.height,
			Ai1 = npc.ai[1],
			Flags = NpcFlags(npc),
			StatueItem = npc.SpawnedFromStatue ? WorldGen.StatueStyleToItem((int)npc.ai[1]) : 0,
		};
		ctx.Player = new NativeDropPlayer { Luck = p.luck, CenterX = p.Center.X, CenterY = p.Center.Y, Flags = PlayerFlags(p) };
		ctx.World = new NativeDropWorld
		{
			Flags = WorldFlags(),
			WaveNumber = NPC.waveNumber,
			WorldSurface = Main.worldSurface,
			RockLayer = Main.rockLayer,
			UnderworldLayer = Main.UnderworldLayer,
			MaxTilesX = Main.maxTilesX,
			MaxTilesY = Main.maxTilesY,
			MoneyMult = GameDifficultyData.EnemyMoneyDropMultiplier.Sample(Main.Difficulty),
			DamageMult = GameDifficultyData.EnemyDamageMultiplier.Sample(Main.Difficulty),
			ActivePlayers = Main.CurrentFrameFlags.ActivePlayersCount,
			NetMode = Main.netMode,
			ItemCount = ItemID.Count,
		};
		ctx.IsInSimulation = info.IsInSimulation ? 1u : 0u;
		ctx.IsExpert = info.IsExpertMode ? 1u : 0u;
		ctx.IsMaster = info.IsMasterMode ? 1u : 0u;
		ctx.PlayersLen = slots.Length;
		ctx.NoGravityLen = no.Length;
		ctx.CachedLen = ca.Length;
		ctx.NetIdTypesLen = pairs.Count / 2;

		fixed (byte* nm = name)
		fixed (NativeDropSlot* sp = slots)
		fixed (int* np = no)
		fixed (int* cp = ca)
		fixed (int* pp = pr)
		{
			ctx.GivenName = nm;
			ctx.Players = sp;
			ctx.NoGravity = np;
			ctx.Cached = cp;
			ctx.NetIdTypes = pp;
			return trs_drop_resolve(&ctx, rng, rows, RowCap, count, fault);
		}
	}

	private static byte[] GivenNameKey(NPC npc)
	{
		if (string.IsNullOrEmpty(npc.GivenName)) return null;
		foreach (string key in NamedNpcKeys)
		{
			if (npc.GivenName == Language.GetTextValue(key)) return Encoding.UTF8.GetBytes(key + "\0");
		}
		return null;
	}

	private static uint NpcFlags(NPC npc)
	{
		uint f = 0;
		if (npc.friendly) f |= NpcFriendly;
		if (npc.boss) f |= NpcBoss;
		if (npc.HasPlayerTarget) f |= NpcHasPlayerTarget;
		if (npc.SpawnedFromStatue) f |= NpcSpawnedFromStatue;
		if (NPCID.Sets.DontDropDungeonKeysOrSouls[npc.type]) f |= NpcNoKeysOrSouls;
		if (NPCID.Sets.SlimeCanContainItems[npc.type]) f |= NpcSlimeCanContain;
		if (npc.RedHatSkeletronAdjustmentsEnabled()) f |= NpcRedHat;
		if (npc.AI_120_HallowBoss_IsGenuinelyEnraged()) f |= NpcEmpressEnraged;
		return f;
	}

	private static uint PlayerFlags(Player p)
	{
		uint f = 0;
		if (p.ZoneCorrupt) f |= PlayerCorrupt;
		if (p.ZoneCrimson) f |= PlayerCrimson;
		if (p.ZoneHallow) f |= PlayerHallow;
		if (p.ZoneJungle) f |= PlayerJungle;
		if (p.ZoneDungeon) f |= PlayerDungeon;
		if (p.ZoneSnow) f |= PlayerSnow;
		if (p.ZoneBeach) f |= PlayerBeach;
		if (p.ZoneDesert) f |= PlayerDesert;
		if (p.HasItemInInventoryOrOpenVoidBag(1786)) f |= PlayerHas1786;
		return f;
	}

	private static uint WorldFlags()
	{
		uint w = 0;
		if (Main.hardMode) w |= WHardmode;
		if (Main.expertMode) w |= WExpert;
		if (Main.masterMode) w |= WMaster;
		if (Main.halloween) w |= WHalloween;
		if (Main.xMas) w |= WXmas;
		if (Main.snowMoon) w |= WSnowMoon;
		if (Main.pumpkinMoon) w |= WPumpkinMoon;
		if (Main.dayTime) w |= WDayTime;
		if (Main.bloodMoon) w |= WBloodMoon;
		if (Main.remixWorld) w |= WRemix;
		ItemDefaultsBridge.PushWorldConditions();
		if (Main.tenthAnniversaryWorld) w |= WTenth;
		if (Main.dontStarveWorld) w |= WDontStarve;
		if (WorldGen.Skyblock.lowTiles) w |= WSkyblockLow;
		if (WorldGen.Skyblock.noAltars) w |= WSkyblockNoAltars;
		if (WorldGen.crimson) w |= WCrimson;
		if (NPC.downedBoss1) w |= WDownedEye;
		if (NPC.downedBoss3) w |= WDownedBoss3;
		if (NPC.downedPlantBoss) w |= WDownedPlantera;
		if (NPC.downedMechBoss1) w |= WDownedMech1;
		if (NPC.downedMechBoss2) w |= WDownedMech2;
		if (NPC.downedMechBoss3) w |= WDownedMech3;
		if (NPC.downedMechBossAny) w |= WDownedMechAny;
		if (Main.WindyEnoughForKiteDrops) w |= WWindy;
		if (SpecialSeedFeatures.Mechdusa) w |= WMechdusa;
		if (SpecialSeedFeatures.ShouldDropExtraGel) w |= WExtraGel;
		if (NPC.AnyNPCs(125)) w |= WAliveRetinazer;
		if (NPC.AnyNPCs(126)) w |= WAliveSpazmatism;
		if (NPC.AnyNPCs(127)) w |= WAlivePrime;
		if (NPC.AnyNPCs(134)) w |= WAliveDestroyer;
		return w;
	}

	/// The ordered effects, as the managed resolver makes them (CommonCode.DropItemFromNPC, DropItemLocalPerClient...,
	/// DropItemForEachInteractingPlayerOnThePlayer). The spawn draws nothing: its velocity and its prefix (the native
	/// Prefix(-1) roll, 0 for none) are the native ones.
	private static void ApplyEffects(DropAttemptInfo info, NativeDropEffectRow* rows, int count)
	{
		NPC npc = info.npc;
		for (int k = 0; k < count; k++)
		{
			NativeDropEffectRow r = rows[k];
			switch (r.Kind)
			{
				case EffectSpawn:
				{
					bool local = r.OwnerKind == OwnerLocalPerClient;
					bool interactionRequired = r.A != 0;
					int idx = Item.NewItem(npc.GetItemSource_Loot(), new Vector2(r.X, r.Y), r.Item, r.Stack, r.Prefix, velocity: new Vector2(r.VelX, r.VelY), noBroadcast: local);
					if (local)
					{
						Main.item[idx].MakeInstanced((Player p) => npc.playerInteraction[p.whoAmI] || !interactionRequired);
					}
					else
					{
						CommonCode.ModifyItemDropFromNPC(npc, idx);
					}
					_spawns++;
					break;
				}
				case EffectMerged:
					Item.cachedItemSpawnsByType[r.Item] += r.Stack;
					_merges++;
					break;
				case EffectClearValue:
					npc.value = 0f;
					break;
				default:
					throw new InvalidOperationException("drop effect kind " + r.Kind);
			}
		}
	}

	// ---------------------------------------------------------------------------------------------------------------
	// The sweep (DROPS_SWEEP=1). Each case: managed on a scratch NPC from one Main.rand state, then native from the same
	// state. The spawns the managed run made (new world item slots, in slot order) and the cache merges are compared with
	// the native rows (spawns in row order, merges as sums per type), and the final RNG state.

	private static void RunSweep()
	{
		_sweepDone = true;
		_checking = true;
		var savedRand = Main.rand;
		var savedItems = (WorldItem[])Main.item.Clone();
		var savedCache = (int[])Item.cachedItemSpawnsByType.Clone();
		var savedWorld = SaveWorld();
		int printed = 0;
		try
		{
			var keys = ContentSamples.NpcsByNetId.Keys.OrderBy(k => k).ToList();
			float[] difficulties = { 0f, GameDifficultyLevel.Expert, GameDifficultyLevel.Master };
			int[] seeds = { 1, 7, 12345 };
			for (int combo = 0; combo < 4; combo++)
			{
				foreach (float diff in difficulties)
				{
					foreach (int seed in seeds)
					{
						foreach (int key in keys)
						{
							SetWorld(combo, diff);
							_sweepCases++;
							string bad = SweepCase(key, seed, combo, diff, savedItems, savedCache);
							if (bad != null)
							{
								_sweepMismatch++;
								string tag = "combo " + combo + " diff " + diff + " " + bad.Split(':')[1].Split('\n')[0].Trim();
								_sweepTags[tag] = _sweepTags.TryGetValue(tag, out int tc) ? tc + 1 : 1;
								_sweepNetIds.Add(key);
								if (printed++ < 10) Console.WriteLine("[DROPS] mismatch " + bad);
							}
						}
					}
				}
			}
		}
		finally
		{
			RestoreWorld(savedWorld);
			Main.rand = savedRand;
			for (int i = 0; i < savedItems.Length; i++) Main.item[i] = savedItems[i];
			Array.Copy(savedCache, Item.cachedItemSpawnsByType, savedCache.Length);
			_checking = false;
		}
		Console.WriteLine("[DROPS] sweep: cases " + _sweepCases + ", mismatches " + _sweepMismatch + ", net ids " + _sweepNetIds.Count);
		foreach (var kv in _sweepTags.OrderBy(k => k.Key)) Console.WriteLine("[DROPS] sweep tag: " + kv.Key + " = " + kv.Value);
		Console.WriteLine("[DROPS] sweep net ids: " + string.Join(" ", _sweepNetIds.OrderBy(k => k)));
	}

	private static string SweepCase(int netId, int seed, int combo, float diff, WorldItem[] savedItems, int[] savedCache)
	{
		var savedTime = (int[])Main.timeItemSlotCannotBeReusedFor.Clone();
		var pl = new Player();
		SetZones(pl, combo);
		var npc = new NPC();
		npc.SetDefaults(netId);
		npc.position = new Vector2(2000f, 1500f);
		float value0 = npc.value;
		var info = new DropAttemptInfo { npc = npc, player = pl, IsInSimulation = false, IsExpertMode = Main.expertMode, IsMasterMode = Main.masterMode };

		// Managed, on empty item slots. The end state is compared, not the spawns: a local-per-client spawn ends as an
		// inactive slot locked by MakeInstanced (TurnToAir zeroes the item on a server), so only its slot state shows.
		ClearSlots();
		Main.rand = new UnifiedRandom(seed);
		info.rng = Main.rand;
		bool managedThrew = false;
		try { Main.ItemDropSolver.TryDropping(info); }
		catch (Exception) { managedThrew = true; }
		var managedSlots = SlotStates();
		var managedMerged = MergeDeltas(savedCache);
		float managedValue = npc.value;
		NativeNpcRng managedRng = NpcBridge.ReadRng();
		RestoreWorldSlots(savedItems, savedTime, savedCache);

		// Native, from the same state, applied through the live path: the RNG is written as Run does, then ApplyEffects
		// (NewItem, MakeInstanced or ModifyItemDropFromNPC, the cache merges, the value).
		ClearSlots();
		npc.value = value0;
		Main.rand = new UnifiedRandom(seed);
		NativeNpcRng rng = NpcBridge.ReadRng();
		int count = 0, fault = 0, code = CodeOk;
		string applyThrew = null;
		long savedSpawns = _spawns, savedMerges = _merges;
		fixed (NativeDropEffectRow* rows = _rows)
		{
			code = Resolve(info, &rng, rows, &count, &fault);
			if (code == CodeOk)
			{
				NpcBridge.WriteRng(ref rng);
				try { ApplyEffects(info, rows, count); }
				catch (Exception e) { applyThrew = e.GetType().Name + ": " + e.Message; }
			}
		}
		_spawns = savedSpawns;
		_merges = savedMerges;
		var nativeSlots = SlotStates();
		var nativeMerged = MergeDeltas(savedCache);
		float nativeValue = npc.value;
		NativeNpcRng nativeRng = NpcBridge.ReadRng();
		RestoreWorldSlots(savedItems, savedTime, savedCache);

		bool nativeOk = code == CodeOk;
		string verdict = null;
		if (managedThrew || !nativeOk)
		{
			if (managedThrew != !nativeOk) verdict = "fault mismatch (managed threw " + managedThrew + ", native code " + code + " fault " + fault + ")";
		}
		else if (applyThrew != null) verdict = "apply threw " + applyThrew;
		else if (!managedSlots.SequenceEqual(nativeSlots)) verdict = "slot state";
		else if (!managedMerged.SequenceEqual(nativeMerged)) verdict = "merge list";
		else if (managedValue != nativeValue) verdict = "npc value (managed " + managedValue + ", native " + nativeValue + ")";
		else if (!SameRngState(managedRng, nativeRng)) verdict = "rng position";
		if (verdict == null) return null;
		return "net " + netId + " seed " + seed + " combo " + combo + " difficulty " + diff + ": " + verdict
			+ "\n  managed slots " + string.Join(" ; ", managedSlots) + " merges " + ShowMap(managedMerged) + " value " + managedValue
			+ "\n  native  slots " + string.Join(" ; ", nativeSlots) + " merges " + ShowMap(nativeMerged) + " value " + nativeValue;
	}

	/// Every world item slot to empty (a fresh WorldItem each) and the instanced locks cleared.
	private static void ClearSlots()
	{
		for (int i = 0; i < Main.item.Length; i++) Main.item[i] = new WorldItem();
		Array.Clear(Main.timeItemSlotCannotBeReusedFor, 0, Main.timeItemSlotCannotBeReusedFor.Length);
	}

	/// The non-empty slots (slot 400 excluded): active, type, stack, prefix, the instanced lock, position.
	private static List<string> SlotStates()
	{
		var list = new List<string>();
		for (int i = 0; i < Main.item.Length; i++)
		{
			if (i == 400) continue;
			WorldItem it = Main.item[i];
			int locked = Main.timeItemSlotCannotBeReusedFor[i];
			if (it == null || (!it.active && it.type == 0 && it.stack == 0 && locked == 0)) continue;
			list.Add(i + ":" + it.active + "/" + it.type + "/" + it.stack + "/" + it.prefix + "/" + locked + "/" + it.position.X + "," + it.position.Y);
		}
		return list;
	}

	/// The cache deltas by type (the managed merges), from the state the case started with.
	private static SortedDictionary<int, int> MergeDeltas(int[] savedCache)
	{
		var merged = new SortedDictionary<int, int>();
		for (int t = 0; t < savedCache.Length; t++)
		{
			int delta = Item.cachedItemSpawnsByType[t] - savedCache[t];
			if (delta != 0 && savedCache[t] != -1) merged[t] = delta;
		}
		return merged;
	}

	private static void RestoreWorldSlots(WorldItem[] savedItems, int[] savedTime, int[] savedCache)
	{
		for (int i = 0; i < Main.item.Length; i++) Main.item[i] = savedItems[i];
		Array.Copy(savedTime, Main.timeItemSlotCannotBeReusedFor, savedTime.Length);
		Array.Copy(savedCache, Item.cachedItemSpawnsByType, savedCache.Length);
	}

	private static bool SameRngState(NativeNpcRng a, NativeNpcRng b)
	{
		return ItemBridge.SameRng(&a, &b);
	}

	private static string ShowMap(SortedDictionary<int, int> m) => "{" + string.Join(" ", m.Select(kv => kv.Key + "+" + kv.Value)) + "}";

	private static void SetZones(Player pl, int combo)
	{
		if (combo != 3) return;
		pl.ZoneDungeon = true;
		pl.ZoneJungle = true;
		pl.ZoneSnow = true;
		pl.ZoneHallow = true;
		pl.ZoneCorrupt = true;
	}

	// The sweep's world sets: 0 none; 1 hard mode, the bosses and a snow moon at wave 20; 2 the remix, tenth anniversary,
	// Halloween and Christmas, don't-starve, crimson, skyblock; 3 hard mode, blood moon at night, pumpkin moon, wave 16.
	private struct SavedWorld
	{
		internal bool Hard, Halloween, Xmas, Snow, Pumpkin, Day, Blood, Remix, Tenth, DontStarve, LowTiles, NoAltars, Crimson;
		internal bool Boss1, Boss3, Plantera, Mech1, Mech2, Mech3, MechAny;
		internal int Wave;
		internal float? DifficultyOverride;
	}

	private static SavedWorld SaveWorld() => new SavedWorld
	{
		Hard = Main.hardMode, Halloween = Main.halloween, Xmas = Main.xMas, Snow = Main.snowMoon, Pumpkin = Main.pumpkinMoon,
		Day = Main.dayTime, Blood = Main.bloodMoon, Remix = Main.remixWorld, Tenth = Main.tenthAnniversaryWorld,
		DontStarve = Main.dontStarveWorld, LowTiles = WorldGen.Skyblock.lowTiles, NoAltars = WorldGen.Skyblock.noAltars,
		Crimson = WorldGen.crimson, Boss1 = NPC.downedBoss1, Boss3 = NPC.downedBoss3, Plantera = NPC.downedPlantBoss,
		Mech1 = NPC.downedMechBoss1, Mech2 = NPC.downedMechBoss2, Mech3 = NPC.downedMechBoss3, MechAny = NPC.downedMechBossAny,
		Wave = NPC.waveNumber, DifficultyOverride = (float?)DifficultyOverride.GetValue(null),
	};

	private static void RestoreWorld(SavedWorld s)
	{
		Main.hardMode = s.Hard; Main.halloween = s.Halloween; Main.xMas = s.Xmas; Main.snowMoon = s.Snow; Main.pumpkinMoon = s.Pumpkin;
		Main.dayTime = s.Day; Main.bloodMoon = s.Blood; Main.remixWorld = s.Remix; Main.tenthAnniversaryWorld = s.Tenth;
		Main.dontStarveWorld = s.DontStarve; WorldGen.Skyblock.lowTiles = s.LowTiles; WorldGen.Skyblock.noAltars = s.NoAltars;
		WorldGen.crimson = s.Crimson; NPC.downedBoss1 = s.Boss1; NPC.downedBoss3 = s.Boss3; NPC.downedPlantBoss = s.Plantera;
		NPC.downedMechBoss1 = s.Mech1; NPC.downedMechBoss2 = s.Mech2; NPC.downedMechBoss3 = s.Mech3; NPC.downedMechBossAny = s.MechAny;
		NPC.waveNumber = s.Wave; DifficultyOverride.SetValue(null, s.DifficultyOverride);
	}

	private static void SetWorld(int combo, float diff)
	{
		DifficultyOverride.SetValue(null, (float?)diff);
		if (Main.Difficulty != diff && !_difficultyWarned)
		{
			_difficultyWarned = true;
			Console.WriteLine("[DROPS] sweep: difficulty override not applied (Main.Difficulty " + Main.Difficulty + " for " + diff + ")");
		}
		Main.hardMode = combo == 1 || combo == 2 || combo == 3;
		Main.halloween = combo == 2;
		Main.xMas = combo == 2;
		Main.snowMoon = combo == 1;
		Main.pumpkinMoon = combo == 3;
		Main.dayTime = combo != 3;
		Main.bloodMoon = combo == 3;
		Main.remixWorld = combo == 2;
		Main.tenthAnniversaryWorld = combo == 2;
		Main.dontStarveWorld = combo == 2;
		WorldGen.Skyblock.lowTiles = combo == 2;
		WorldGen.Skyblock.noAltars = combo == 2;
		WorldGen.crimson = combo == 2 || combo == 3;
		bool bosses = combo == 1 || combo == 2;
		NPC.downedBoss1 = bosses;
		NPC.downedBoss3 = combo == 1;
		NPC.downedPlantBoss = combo == 1;
		NPC.downedMechBoss1 = combo == 1;
		NPC.downedMechBoss2 = combo == 1;
		NPC.downedMechBoss3 = combo == 1;
		NPC.downedMechBossAny = combo == 1;
		NPC.waveNumber = combo == 1 ? 20 : combo == 3 ? 16 : 0;
	}

	internal static void Report()
	{
		if (!LiveEnv && !SweepEnv) return;
		Console.WriteLine("[DROPS] native=" + _native + " managed=" + _managed + " failures=" + _failures + " spawns=" + _spawns + " merges=" + _merges);
	}
}
