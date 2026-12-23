using System;
using System.Collections.Generic;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.ID;

namespace Terraria.PortDiag;

// ABI 33 (plans/58, N33-001): the ItemCheck family's plumbing on the host side. The Rust side is player.rs, section
// "ABI 33" of its module comment.
//
// * The item table. Item entries (units 13..24) get ItemRows rows of NativePlayerItemRow, one buffer per nesting depth:
//   rows 0..58 are Player.inventory, rows 59 and 60 the loose Item arguments of the call (items that are not inventory
//   objects). RunNative packs the table and keeps a restore copy (BeginItems); the pump applies the rows native code
//   marked dirty (state.ItemDirty) before every command and at DONE, and repacks the table after every command; a native
//   failure restores every row from the copy (RestoreItems).
// * The argument rule. The rewriter mode player-unit-boundaries turns each item entry method into a wrapper that packs
//   its arguments into a PlayerArgs by parameter type (int/bool/enum/Item row/NPC or Projectile index/ItemCheckContext
//   -> one int, float -> one float, double -> two ints, Vector2 -> two floats, Point -> two ints, Rectangle -> four ints;
//   out parameters take no slot), calls RunEntry, and on success reads the return value and every ref/out parameter back
//   in declaration order. Otherwise it calls the managed body <Name>CSharp.
// * CALLs. 1000 + entry calls a hooked entry by name; 512.. are reflected CALLs of managed methods the family calls
//   (presentation, other ABIs). Both marshal their arguments and outputs by the same rule, through reflection
//   (ExecuteReflectedCall). 147..157 are special CALLs (player.rs PLAYER_CALL_CUT_TILES_FOR_ITEM ..).
// * ABI 34: the table grows to 101 rows for the buff / equipment / regen entries: 61..80 GetEffectiveArmor(0..19),
//   81..90 GetEffectiveDye(0..9), 91..95 miscEquips, 96..100 miscDyes (player.rs PLAYER_ITEM_ROW_ARMOR ..). How many rows
//   an entry gets is Rust's answer (trs_player_item_rows: 0, 61 or 101), cached per entry. An Item argument that is an
//   equipped object packs as its equipment row; an entry whose table does not reach that row runs managed.
// * Census hook. ItemCheckWrapped has a typed hook (RunItemCheckWrapped) bracketed by ItemUseScope, which the server's
//   PLAYER_CENSUS census sets to act as the synthetic player's client during item phases (PlayerCensus.cs). Null otherwise.

/// The arguments and outputs of one item-entry call (the rule above). Built by the rewritten wrappers.
internal unsafe struct PlayerArgs
{
	internal NativeNpcCommand Command;
	internal NativeNpcCommand Done;
	internal Item Loose0, Loose1;
	private int _ni, _nf, _oi, _of, _loose;
	internal bool Overflow;
	/// 1 + the highest item-table row an Item argument packed as (0: none); RunEntry refuses a table that is too short.
	internal int MaxRowPlus1;

	internal void I(int v) { if (_ni < 8) Command.Ints[_ni++] = v; else Overflow = true; }
	internal void B(bool v) { I(v ? 1 : 0); }
	internal void F(float v) { if (_nf < 8) Command.Floats[_nf++] = v; else Overflow = true; }
	internal void D(double v) { long bits = BitConverter.DoubleToInt64Bits(v); I((int)(bits & 0xFFFFFFFF)); I((int)(bits >> 32)); }
	internal void V(Vector2 v) { F(v.X); F(v.Y); }
	internal void P(Point v) { I(v.X); I(v.Y); }
	internal void R(Rectangle v) { I(v.X); I(v.Y); I(v.Width); I(v.Height); }
	internal void Npc(NPC n) { I(n == null ? -1 : n.whoAmI); }
	/// ABI 35: an object argument (PlayerDeathReason, Entity, string) as a handle (PlayerBridge.PushArgObject).
	internal void Obj(object o) { I(PlayerBridge.PushArgObject(o)); }
	/// ABI 35: a PlayerNPCHitSource as its item type, projectile type and handle of its string.
	internal void Hit(PlayerNPCHitSource h) { I(h.ItemType); I(h.ProjType); Obj(h.Other); }
	internal void Proj(Projectile j) { I(j == null ? -1 : j.whoAmI); }

	/// An Item argument: its inventory slot when it is one of p's inventory objects, else a loose row (59, 60).
	internal void Item(Player p, Item item)
	{
		int slot = PlayerBridge.InventorySlotOf(p, item);
		if (slot < 0) slot = PlayerBridge.EquipRowOf(p, item);
		if (slot >= 0) { I(slot); if (slot + 1 > MaxRowPlus1) MaxRowPlus1 = slot + 1; return; }
		if (item == null) { I(-1); return; }
		if (PlayerBridge.ItemRowLoose0 + 2 > MaxRowPlus1) MaxRowPlus1 = PlayerBridge.ItemRowLoose0 + 2;
		if (_loose == 0) { Loose0 = item; _loose = 1; I(PlayerBridge.ItemRowLoose0); }
		else if (_loose == 1 && !ReferenceEquals(item, Loose0)) { Loose1 = item; _loose = 2; I(PlayerBridge.ItemRowLoose0 + 1); }
		else if (ReferenceEquals(item, Loose0)) I(PlayerBridge.ItemRowLoose0);
		else if (ReferenceEquals(item, Loose1)) I(PlayerBridge.ItemRowLoose0 + 1);
		else Overflow = true;
	}

	internal int OutI() => _oi < 8 ? Done.Ints[_oi++] : 0;
	internal bool OutB() => OutI() != 0;
	internal float OutF() => _of < 8 ? Done.Floats[_of++] : 0f;
	internal double OutD() { uint lo = (uint)OutI(); uint hi = (uint)OutI(); return BitConverter.Int64BitsToDouble((long)(((ulong)hi << 32) | lo)); }
	internal Vector2 OutV() { float x = OutF(); return new Vector2(x, OutF()); }
	internal Point OutP() { int x = OutI(); return new Point(x, OutI()); }
	internal Rectangle OutR() { int x = OutI(), y = OutI(), w = OutI(); return new Rectangle(x, y, w, OutI()); }
}

internal static unsafe partial class PlayerBridge
{
	internal const int ItemRows = 101, ItemRowsAbi33 = 61, ItemRowLoose0 = 59;
	internal const int ItemRowArmor = 61, ItemRowDye = 81, ItemRowMiscEquip = 91, ItemRowMiscDye = 96;
	private const int InventoryRows = 59;
	private static readonly Item[] _looseItems = new Item[64 * 2];
	private static readonly int[] _itemCounts = new int[64]; // rows packed per nesting depth
	private static readonly bool[] _itemsPacked = new bool[64]; // whether the entry at that depth packed its table (and its restore copy)
	private static readonly short[] _itemRowCount = NewRowCounts();

	private static short[] NewRowCounts() { short[] a = new short[PlayerEntry.Slots]; for (int k = 0; k < a.Length; k++) a[k] = -1; return a; }

	/// How many item-table rows `entry` gets (Rust's trs_player_item_rows: 0, 61 or 101), cached.
	internal static int ItemRowCount(int entry)
	{
		if (entry < 0 || entry >= PlayerEntry.Slots) return 0;
		short n = _itemRowCount[entry];
		if (n < 0) { n = (short)Math.Clamp(trs_player_item_rows(entry), 0, ItemRows); _itemRowCount[entry] = n; }
		return n;
	}

	/// ABI 34: the equipment row of an equipped Item object (GetEffectiveArmor / GetEffectiveDye / miscEquips / miscDyes),
	/// or -1.
	internal static int EquipRowOf(Player p, Item item)
	{
		if (item == null || p == null) return -1;
		for (int k = 0; k < 20; k++) if (ReferenceEquals(EquipAt(p, ItemRowArmor + k), item)) return ItemRowArmor + k;
		for (int k = 0; k < 10; k++) if (ReferenceEquals(EquipAt(p, ItemRowDye + k), item)) return ItemRowDye + k;
		for (int k = 0; k < 5; k++) if (ReferenceEquals(EquipAt(p, ItemRowMiscEquip + k), item)) return ItemRowMiscEquip + k;
		for (int k = 0; k < 5; k++) if (ReferenceEquals(EquipAt(p, ItemRowMiscDye + k), item)) return ItemRowMiscDye + k;
		return -1;
	}

	/// The Item of equipment row `row` (61..100), or null.
	private static Item EquipAt(Player p, int row)
	{
		if (row >= ItemRowArmor && row < ItemRowDye) { int k = row - ItemRowArmor; return p.armor != null && k < p.armor.Length ? p.GetEffectiveArmor(k) : null; }
		if (row >= ItemRowDye && row < ItemRowMiscEquip) { int k = row - ItemRowDye; return p.dye != null && k < p.dye.Length ? p.GetEffectiveDye(k) : null; }
		if (row >= ItemRowMiscEquip && row < ItemRowMiscDye) { int k = row - ItemRowMiscEquip; return p.miscEquips != null && k < p.miscEquips.Length ? p.miscEquips[k] : null; }
		if (row >= ItemRowMiscDye && row < ItemRows) { int k = row - ItemRowMiscDye; return p.miscDyes != null && k < p.miscDyes.Length ? p.miscDyes[k] : null; }
		return null;
	}

	/// Set by the server census (PLAYER_CENSUS=1) for its item phases: called with true before and false after every
	/// ItemCheckWrapped of a player, native or managed. Null otherwise (the default arm never sets it).
#pragma warning disable CS0649 // set by the server census only
	internal static Action<Player, bool> ItemUseScope;
#pragma warning restore CS0649

	internal static bool IsItemEntry(int entry) => ItemRowCount(entry) > 0;

	internal static int InventorySlotOf(Player p, Item item)
	{
		if (item == null || p.inventory == null) return -1;
		Item[] inv = p.inventory;
		for (int k = 0; k < inv.Length && k < InventoryRows; k++) if (ReferenceEquals(inv[k], item)) return k;
		return -1;
	}

	private static NativePlayerItemRow* ItemTable(int depth) => Buffer<NativePlayerItemRow>(3, depth);

	/// The Item a row of the pump at `depth` maps (null when none).
	internal static Item ItemAtRow(Player p, int row, int depth)
	{
		if (row >= 0 && row < InventoryRows) return p.inventory != null && row < p.inventory.Length ? p.inventory[row] : null;
		if (row >= ItemRowLoose0 && row < ItemRowArmor && depth >= 0 && depth * 2 + 1 < _looseItems.Length) return _looseItems[depth * 2 + row - ItemRowLoose0];
		if (row >= ItemRowArmor && row < ItemRows) return EquipAt(p, row);
		return null;
	}

	private static void BeginItems(Player p, int depth, int count, Item loose0, Item loose1)
	{
		if (depth * 2 + 1 >= _looseItems.Length || depth >= _itemCounts.Length) throw new InvalidOperationException("player pump nested too deep");
		_looseItems[depth * 2] = loose0;
		_looseItems[depth * 2 + 1] = loose1;
		_itemCounts[depth] = count;
		_itemsPacked[depth] = false; // step 11-0: packed at the first native read (Refill), many entries read no row
	}

	/// Packs the table of the pump at `depth`. The first pack of an entry is also its restore copy: native code writes a row only after
	/// it read the table, so the copy precedes every native write.
	private static void RefillItems(Player p, int depth, int count)
	{
		NativePlayerItemRow* table = ItemTable(depth);
		PackItems(p, depth, table, count);
		if (_itemsPacked[depth]) return;
		_itemsPacked[depth] = true;
		trs_mem_copy((byte*)Buffer<NativePlayerItemRow>(4, depth), (byte*)table, (UIntPtr)(count * sizeof(NativePlayerItemRow)));
	}

	private static void PackItems(Player p, int depth, NativePlayerItemRow* table, int count)
	{
		for (int row = 0; row < count; row++) PackItemRow(ItemAtRow(p, row, depth), table + row);
	}

	private static void ApplyDirtyItems(Player p, int depth, NativePlayerItemRow* table, ulong dirty, ulong dirtyHi)
	{
		int count = _itemCounts[depth];
		for (int row = 0; row < count; row++)
		{
			bool d = row < 64 ? (dirty & (1UL << row)) != 0 : (dirtyHi & (1UL << (row - 64))) != 0;
			if (!d) continue;
			Item item = ItemAtRow(p, row, depth);
			if (item != null) ItemRecordBridge.Apply(item, ref table[row].Record);
		}
	}

	private static void RestoreItems(Player p, int depth)
	{
		if (!_itemsPacked[depth]) return; // the table was never read, so nothing was written
		NativePlayerItemRow* copy = Buffer<NativePlayerItemRow>(4, depth);
		int count = _itemCounts[depth];
		for (int row = 0; row < count; row++)
		{
			Item item = ItemAtRow(p, row, depth);
			if (item != null && copy[row].Present != 0) ItemRecordBridge.Apply(item, ref copy[row].Record);
		}
	}

	private static bool SetAt(bool[] set, int t) => t >= 0 && t < set.Length && set[t];

	/// One row: the record and the ItemID.Sets facts of its type (player.rs PLAYER_ITEM_SET_*).
	internal static void PackItemRow(Item item, NativePlayerItemRow* row)
	{
		*row = default;
		row->ExtractinatorMode = -1;
		row->SortingPriorityRopes = -1;
		if (item == null) return;
		row->Present = 1;
		ItemRecordBridge.Pack(item, ref row->Record);
		int t = item.type;
		bool inRange = t >= 0 && t < ItemID.Count;
		ulong s = inRange ? (_typeSets[t] != 0 ? _typeSets[t] : _typeSets[t] = TypeSets(item, t) | TypeSetsKnown) & ~TypeSetsKnown : TypeSets(item, t);
		if (item.IsAir) s |= 1UL << 0;
		if (item.CanBeQuickUsed) s |= 1UL << 30;
		row->Sets = s;
		if (inRange)
		{
			row->ExtractinatorMode = ItemID.Sets.ExtractinatorMode[t];
			row->StaffMinionSlots = ItemID.Sets.StaffMinionSlotsRequired[t];
			row->SortingPriorityRopes = ItemID.Sets.SortingPriorityRopes[t];
		}
	}

	/// The set bits that depend on the item type alone, kept per type (the ItemID sets and the currencies are fixed after content load).
	private const ulong TypeSetsKnown = 1UL << 63;
	private static readonly ulong[] _typeSets = new ulong[ItemID.Count];

	private static ulong TypeSets(Item item, int t)
	{
		ulong s = 0;
		bool inRange = t >= 0 && t < ItemID.Count;
		if (item.IsACoin) s |= 1UL << 1;
		if (item.IsCurrency) s |= 1UL << 2;
		if (item.GetFlexibleTileWand() != null) s |= 1UL << 3;
		if (SetAt(ItemID.Sets.IsAKite, t)) s |= 1UL << 4;
		if (SetAt(ItemID.Sets.ShootsOnUseRelease, t)) s |= 1UL << 5;
		if (SetAt(ItemID.Sets.PlaceTileOnAltUse, t)) s |= 1UL << 6;
		if (SetAt(ItemID.Sets.Torches, t)) s |= 1UL << 7;
		if (SetAt(ItemID.Sets.WaterTorches, t)) s |= 1UL << 8;
		if (SetAt(ItemID.Sets.SummonerWeaponThatScalesWithAttackSpeed, t)) s |= 1UL << 9;
		if (SetAt(ItemID.Sets.IsFood, t)) s |= 1UL << 10;
		if (SetAt(ItemID.Sets.gunProj, t)) s |= 1UL << 11;
		if (SetAt(ItemID.Sets.Yoyo, t)) s |= 1UL << 12;
		if (SetAt(ItemID.Sets.UsesHandPositionForItemLocationOnDisplayDolls, t)) s |= 1UL << 13;
		if (SetAt(ItemID.Sets.UsesBetterMeleeItemLocation, t)) s |= 1UL << 14;
		if (inRange && ItemID.Sets.UniqueTagEffects[t] != null) s |= 1UL << 15;
		if (SetAt(ItemID.Sets.SkipsInitialUseSound, t)) s |= 1UL << 16;
		if (SetAt(ItemID.Sets.SingleUseInGamepad, t)) s |= 1UL << 17;
		if (SetAt(ItemID.Sets.NoMeleeSpeedBonus, t)) s |= 1UL << 18;
		if (inRange && ItemID.Sets.NetUseSoundSync[t].HasValue) { s |= 1UL << 31; if (ItemID.Sets.NetUseSoundSync[t].Value) s |= 1UL << 19; }
		if (SetAt(ItemID.Sets.ItemsThatAllowRepeatedRightClick, t)) s |= 1UL << 20;
		if (SetAt(ItemID.Sets.IsRangedSpecialistWeapon, t)) s |= 1UL << 21;
		if (SetAt(ItemID.Sets.IsPaintScraper, t)) s |= 1UL << 22;
		if (SetAt(ItemID.Sets.IsLavaBait, t)) s |= 1UL << 23;
		if (SetAt(ItemID.Sets.HasAProjectileThatHasAUsabilityCheck, t)) s |= 1UL << 24;
		if (inRange && ItemID.Sets.flowerPacketInfo[t] != null) s |= 1UL << 25;
		if (inRange && ItemID.Sets.ForceConsumption[t].HasValue) { s |= 1UL << 26; if (ItemID.Sets.ForceConsumption[t].Value) s |= 1UL << 27; }
		if (inRange && ItemID.Sets.FoodParticleColors[t] != null) s |= 1UL << 28;
		if (inRange && ItemID.Sets.DrinkParticleColors[t] != null) s |= 1UL << 29;
		return s;
	}

	// ---------------------------------------------------------------------------------------------------------------
	// The hooks the rewritten item-entry wrappers call.

	/// Whether an item entry should try the native path. Without PLAYER_LIVE this is one flag check (and the census
	/// count); the wrapper then calls the managed body without packing anything.
	internal static bool Wants(Player p, int entry)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); return false; }
		if (_updateOff || p == null || !Routed(entry) || !Ready())
		{
			if (entry >= 0 && entry < PlayerEntry.Slots) _managed[entry]++;
			return false;
		}
		return true;
	}

	/// Run an item entry natively with the packed arguments; true when it finished (the outputs are in a.Done).
	internal static bool RunEntry(Player p, int entry, ref PlayerArgs a)
	{
		NativeNpcCommand done = default;
		// Plan 72 10b: the startup check (Ready, which allocates the packing tables) runs first; the linked host's driver can reach
		// this before any player update has run it (the only caller is HotbarDrive).
		bool ran = !a.Overflow && a.MaxRowPlus1 <= ItemRowCount(entry) && Ready() && RunNative(p, entry, ref a.Command, out done, a.Loose0, a.Loose1);
		if (_depth == 0) _argObjects.Clear();
		if (!ran)
		{
			if (entry >= 0 && entry < PlayerEntry.Slots) _managed[entry]++;
			// The managed GrabItemsCSharp that runs next moves world items in Main.item; the world-item table must repack.
			if (entry == PlayerEntry.GrabItems) ItemBridge.InvalidateTick();
			return false;
		}
		a.Done = done;
		_native[entry]++;
		return true;
	}

	// ABI 35: object arguments travel as handles. PlayerArgs.Obj pushes the object here and packs its index (-1: null); the
	// list is emptied when the outermost RunEntry returns (a nested entry reads the handles of its caller's run).
	private static readonly List<object> _argObjects = new List<object>();
	internal static int PushArgObject(object o) { if (o == null) return -1; _argObjects.Add(o); return _argObjects.Count - 1; }
	internal static object ArgObjectAt(int h) => h >= 0 && h < _argObjects.Count ? _argObjects[h] : null;

	/// ItemCheckWrapped(int i): the ABI 32 int hook, bracketed by the census scope.
	internal static void RunItemCheckWrapped(Player p, int entry, int i, Action<int> managed)
	{
		Action<Player, bool> scope = ItemUseScope;
		if (scope == null) { RunVoidInt(p, entry, i, managed); return; }
		scope(p, true);
		try { RunVoidInt(p, entry, i, managed); }
		catch (Exception e) when (ScopeError(e)) { throw; }
		finally { scope(p, false); }
	}

	/// Set with ItemUseScope: told about an exception leaving ItemCheckWrapped inside the scope (Main.UpdateWorld_Players
	/// swallows exceptions from Player.Update silently, so the census would not see one otherwise). Never catches.
#pragma warning disable CS0649 // set by the server census only
	internal static Action<Exception> ItemUseScopeError;
#pragma warning restore CS0649

	private static bool ScopeError(Exception e)
	{
		ItemUseScopeError?.Invoke(e);
		return false;
	}

	// ---------------------------------------------------------------------------------------------------------------
	// Entry CALLs (1000 + entry) and reflected CALLs (512..): method name and parameter count. The ids are player.rs's.

	private const int CallEntryBase = 1000, CallReflectedFirst = 512;

	private static readonly Dictionary<int, (string Name, int Params)> ItemEntryMethods = new Dictionary<int, (string, int)>
	{
		{ 208, ("ItemCheckWrapped", 1) },
		{ 209, ("ItemCheck", 0) },
		{ 210, ("ItemCheck_HandleMount", 0) },
		{ 211, ("ItemCheck_AutoReuseLogic", 1) },
		{ 212, ("ItemCheck_HackHoldStyles", 1) },
		{ 213, ("TryAllowingItemReuse", 1) },
		{ 214, ("ApplyReuseDelay", 0) },
		{ 215, ("ItemCheck_StartActualUse", 1) },
		{ 216, ("AnimatePlayerAndGetItemFrame", 2) },
		{ 217, ("ItemCheck_ManageRightClickFeatures", 0) },
		{ 218, ("TryTogglingShield", 1) },
		{ 219, ("ChangeDir", 1) },
		{ 220, ("StartChanneling", 1) },
		{ 221, ("TryUpdateChannel", 1) },
		{ 222, ("TryCancelChannel", 1) },
		{ 223, ("TryUsingFoxsparksAbility", 1) },
		{ 224, ("ItemCheck_TryStartUse", 2) },
		{ 225, ("ItemCheck_CanUse", 2) },
		{ 226, ("CheckMana", 3) },
		{ 227, ("ItemCheck_ApplyManaRegenDelay", 1) },
		{ 228, ("ApplyPotionDelay", 1) },
		{ 229, ("ApplyLifeAndOrMana", 1) },
		{ 230, ("GetWeaponKnockback", 2) },
		{ 231, ("GetWeaponCrit", 1) },
		{ 232, ("GetWeaponDamage", 1) },
		{ 233, ("HasAmmo", 2) },
		{ 234, ("PickAmmo", 8) },
		{ 235, ("PayDD2CrystalsBeforeUse", 1) },
		{ 236, ("SummonItemCheck", 1) },
		{ 237, ("TryApplyManaHeat", 2) },
		{ 238, ("GetSlowMagicUseTime", 1) },
		{ 240, ("ItemCheck_ApplyUseStyle", 3) },
		{ 241, ("ItemCheck_ApplyHoldStyle", 3) },
		{ 242, ("ApplyItemPositionOffsetFromMount", 1) },
		{ 243, ("ApplyHeadOffsetFromMount", 1) },
		{ 244, ("GetAdjustedItemScale", 1) },
		{ 245, ("ApplyRangeCompensation", 3) },
		{ 246, ("CanVisuallyHoldItem", 1) },
		{ 247, ("FlipItemLocationAndRotationForGravity", 0) },
		{ 248, ("GetArmPosition", 0) },
		{ 256, ("ItemCheck_GetMeleeHitbox", 4) },
		{ 257, ("ItemCheck_MeleeHitNPCs", 4) },
		{ 258, ("ItemCheck_MeleeHitPVP", 4) },
		{ 259, ("ProcessHitAgainstNPC", 5) },
		{ 260, ("ItemCheck_EmitHammushProjectiles", 4) },
		{ 261, ("ItemCheck_CatchCritters", 2) },
		{ 262, ("ResetMeleeHitCooldowns", 0) },
		{ 263, ("UpdateMeleeHitCooldowns", 0) },
		{ 264, ("ApplyAttackCooldown", 0) },
		{ 265, ("CanHitNPCWithMeleeHit", 1) },
		{ 266, ("SetMeleeHitCooldown", 2) },
		{ 267, ("TakeDamageFromJellyfish", 1) },
		{ 268, ("HasNPCBannerBuff", 1) },
		{ 272, ("ItemCheck_Shoot", 4) },
		{ 273, ("SilentlyShootItem", 1) },
		{ 274, ("FindSentryRestingSpot", 4) },
		{ 275, ("LimitPointToPlayerReachableArea", 1) },
		{ 276, ("GetFarthestSpawnPositionOnLine", 3) },
		{ 277, ("PackGemStaffFeatures", 1) },
		{ 288, ("DestroyOldestProximityMinesOverMinesCap", 1) },
		{ 289, ("FindSharpTearsSpot", 1) },
		{ 290, ("ItemCheck_MinionAltFeatureUse", 2) },
		{ 291, ("ItemCheck_TurretAltFeatureUse", 2) },
		{ 304, ("TryPlacingAGolfBallNearANearbyTee", 1) },
		{ 305, ("GetPreferredGolfBallToUse", 1) },
		{ 306, ("GetZenithTarget", 3) },
		{ 320, ("ItemCheck_UseMiningTools", 1) },
		{ 321, ("PickTile", 4) },
		{ 322, ("PickWall", 3) },
		{ 323, ("GetOtherPlayersPickTile", 3) },
		{ 324, ("HasEnoughPickPowerToHurtTile", 2) },
		{ 325, ("IsTargetTileInItemRange", 1) },
		{ 326, ("isNearFairy", 0) },
		{ 327, ("isNearNPC", 2) },
		{ 328, ("ItemCheck_UseLawnMower", 1) },
		{ 329, ("ItemCheck_TryDestroyingDrones", 1) },
		{ 330, ("ItemCheck_UseTeleportRod", 1) },
		{ 331, ("TryReplantingHerbs", 1) },
		{ 332, ("ClearMiningCacheAt", 3) },
		{ 333, ("GetTargetTileWithReverseGravity", 2) },
		{ 336, ("PlaceThing", 2) },
		{ 337, ("UpdatePlacementPreview", 1) },
		{ 338, ("BiomeTorchPlaceStyle", 3) },
		{ 339, ("BiomeTorchHoldStyle", 1) },
		{ 340, ("BiomeCampfirePlaceStyle", 2) },
		{ 341, ("BiomeCampfireHoldStyle", 1) },
		{ 342, ("TorchGodsFlavor", 0) },
		{ 343, ("PlaceThing_Tiles_PlaceIt_ConsumeFlexibleWandMaterial", 0) },
		{ 344, ("GetPlacementPreviewOpacity", 0) },
		{ 352, ("PlaceThing_Walls", 0) },
		{ 353, ("PlaceThing_LockChest", 0) },
		{ 354, ("PlaceThing_ItemInExtractinator", 1) },
		{ 355, ("PlaceThing_XMasTreeTops", 0) },
		{ 356, ("PlaceThing_CannonBall", 0) },
		{ 357, ("PlaceThing_PaintScraper", 0) },
		{ 358, ("PlaceThing_PaintRoller", 0) },
		{ 359, ("PlaceThing_Paintbrush", 0) },
		{ 360, ("PlaceThing_Tiles_BlockPlacementForAssortedThings", 1) },
		{ 361, ("PlaceThing_Tiles_CheckRopeUsability", 1) },
		{ 362, ("PlaceThing_Tiles_CheckWandUsability", 1) },
		{ 363, ("PlaceThing_Tiles_CheckFlexibleWand", 1) },
		{ 364, ("PlaceThing_Tiles_CheckGamepadTorchUsability", 1) },
		{ 365, ("TryPainting", 4) },
		{ 366, ("ShootFromCannon", 2) },
		{ 368, ("ItemCheck_UseBuckets", 1) },
		{ 369, ("ItemCheck_UseWiringTools", 1) },
		{ 370, ("CanDoWireStuffHere", 2) },
		{ 371, ("ItemCheck_PullFishingBobbers", 1) },
		{ 372, ("ItemCheck_ReleaseCritter", 1) },
		{ 373, ("Fishing_GetBait", 2) },
		{ 374, ("PutItemInInventoryFromItemUsage", 1) },
		{ 375, ("HorsemansBlade_SpawnPumpkin", 3) },
		{ 384, ("ItemCheck_OwnerOnlyCode", 4) },
		{ 385, ("ItemCheck_ApplyPetBuffs", 1) },
		{ 386, ("FreeUpPetsAndMinions", 1) },
		{ 387, ("ItemCheck_UseBossSpawners", 2) },
		{ 388, ("ItemCheck_UseEventItems", 1) },
		// ABI 34.
		{ 400, ("UpdateBuffs", 1) },
		{ 448, ("AddBuff", 3) }, { 449, ("DelBuff", 1) }, { 450, ("ClearBuff", 1) }, { 451, ("FindBuffIndex", 1) }, { 452, ("CountBuffs", 0) },
		{ 453, ("UpdateHungerBuffs", 0) }, { 454, ("TryToResetHungerToNeutral", 0) }, { 455, ("UpdateStarvingState", 1) }, { 456, ("UpdateProjectileCaches", 1) },
		{ 457, ("ResetProjectileCaches", 0) }, { 458, ("UpdateImmunity", 0) }, { 459, ("AdjustRemainingPotionSickness", 0) }, { 460, ("UpdateAbigailStatus", 0) },
		{ 461, ("UpdateStormTigerStatus", 0) },
		{ 464, ("ResetEffects", 0) }, { 465, ("UpdatePermanentBoosters", 0) },
		{ 480, ("UpdateEquips", 1) }, { 481, ("GrantPrefixBenefits", 1) }, { 482, ("ApplyEquipVanity", 2) }, { 483, ("IsItemSlotUnlockedAndUsable", 1) },
		{ 484, ("RefreshInfoAccsFromItemType", 1) }, { 485, ("RefreshMechanicalAccsFromItemType", 1) }, { 486, ("RefreshAutoKitingFromItemTypeAndSlot", 2) },
		{ 487, ("RefreshInfoAccsFromTeamPlayers", 0) }, { 488, ("CanUseStressBall", 0) }, { 489, ("SpawnHallucination", 1) },
		{ 496, ("GrantArmorBenefits", 1) },
		{ 512, ("ApplyEquipFunctional", 2) },
		{ 544, ("UpdateArmorSets", 1) }, { 545, ("Update_TimerCrit", 0) }, { 546, ("Update_SnappingStone", 0) }, { 547, ("Update_SnakeBand", 0) },
		{ 548, ("Update_AmmoCycler", 0) }, { 549, ("Update_SentryBackpack", 0) }, { 550, ("Update_HarpyCharm", 0) }, { 551, ("UpdateMaxTurrets", 0) },
		{ 552, ("CapAttackSpeeds", 0) },
		{ 560, ("UpdateLuck", 0) }, { 561, ("UpdateLuckFactors", 0) }, { 562, ("RecalculateLuck", 0) }, { 563, ("RollLuck", 1) }, { 564, ("RollBadLuck", 1) },
		{ 565, ("RollOnlyBadLuck", 1) }, { 566, ("RollBadLuckExtreme", 1) }, { 567, ("RollOnlyBadLuckExtreme", 1) }, { 568, ("AddCoinLuck", 2) },
		{ 569, ("UpdateSunScorch", 0) }, { 570, ("UpdateBiomes", 0) },
		{ 576, ("UpdateLifeRegen", 0) }, { 577, ("UpdateManaRegen", 0) }, { 578, ("ApplyManaRegenerationDelay", 0) }, { 579, ("HurtLifeRegen", 1) },
		// ABI 32 unit 11 UpdateNetOffset(bool fallThrough, bool ignorePlats): entry CALL from Ghost (ABI 35 unit 38).
		{ 199, ("UpdateNetOffset", 2) },
		// Plan 72 10b-8 fix: ResizeHitbox as an entry CALL (UpdatePortableStoolUsage, entry 983).
		{ 200, ("ResizeHitbox", 0) },
		// ABI 35 (player.rs "ABI 35" table; units 37..42). No ABI 35 entry takes an Item: no rows.
		{ 592, ("Hurt", 8) }, { 593, ("KillMe", 4) }, { 594, ("KillMeForGood", 0) }, { 595, ("KillMe_DustExplosion", 2) },
		{ 608, ("ShadowDodge", 0) }, { 609, ("BrainOfConfusionDodge", 0) }, { 610, ("NinjaDodge", 0) }, { 611, ("UpdateDead", 0) }, { 612, ("Ghost", 0) },
		{ 613, ("SetOrRequestSpectating", 1) },
		{ 624, ("Spawn", 1) }, { 625, ("Spawn_SetPositionAtWorldSpawn", 0) }, { 626, ("Spawn_SetPosition", 2) }, { 627, ("Spawn_SetPositionAtTeamSpawn", 1) },
		{ 631, ("FindSpawn", 0) }, { 632, ("RemoveSpawn", 0) },
		{ 633, ("ChangeSpawn", 2) },
		{ 640, ("Teleport", 3) }, { 641, ("MagicConch", 0) }, { 642, ("Shellphone_Spawn", 0) }, { 643, ("DemonConch", 0) }, { 644, ("TeleportationPotion", 0) },
		{ 656, ("StatusFromNPC", 1) }, { 657, ("StatusToNPC", 2) }, { 658, ("StatusToPlayerPvP", 2) },
		{ 672, ("OnHit", 3) }, { 673, ("CollideWithNPCs", 6) }, { 674, ("ApplyDamageToNPC", 8) }, { 675, ("ApplyDamageToNPC", 6) },
		{ 676, ("GiveImmuneTimeForCollisionAttack", 1) }, { 677, ("CanNPCBeHitByPlayerOrPlayerProjectile", 2) },
	};

	private static readonly Dictionary<int, (string Name, int Params)> ReflectedCalls = new Dictionary<int, (string, int)>
	{
		{ 512, ("ItemCheck_EmitHeldItemLight", 1) }, { 513, ("ItemCheck_EmitFoodParticles", 1) }, { 514, ("ItemCheck_EmitDrinkParticles", 1) },
		{ 515, ("ItemCheck_EmitUseVisuals", 2) }, { 516, ("ItemCheck_GetMeleeHitboxParticles", 2) }, { 517, ("ItemCheck_PlayInstruments", 1) },
		{ 518, ("EmitMaxManaEffect", 0) }, { 519, ("RotatedRelativePoint", 4) }, { 520, ("SetCompositeArmBack", 3) }, { 521, ("SetCompositeArmFront", 3) },
		{ 522, ("FindBuffIndex", 1) }, { 523, ("beeType", 0) }, { 524, ("beeDamage", 1) }, { 525, ("beeKB", 1) }, { 526, ("HealEffect", 2) },
		{ 527, ("ManaEffect", 1) }, { 528, ("CountItem", 2) }, { 529, ("Teleport", 3) }, { 530, ("RemoveAllGrapplingHooks", 0) },
		{ 531, ("TryToResetHungerToNeutral", 0) }, { 532, ("ConsumeItem", 3) }, { 533, ("MagicConch", 0) }, { 534, ("DemonConch", 0) },
		{ 535, ("Shellphone_Spawn", 0) }, { 536, ("DoPotionOfReturnTeleportationAndSetTheComebackPoint", 0) }, { 537, ("TeleportationPotion", 0) },
		{ 538, ("CanConsumeConsumableItem", 1) }, { 539, ("StatusToPlayerPvP", 2) }, { 540, ("StatusToNPC", 2) }, { 541, ("Heal", 1) },
		{ 542, ("ApplyRapidAttackBonus", 3) }, { 543, ("RollBadLuck", 1) }, { 544, ("RollOnlyBadLuckExtreme", 1) }, { 545, ("GetArmorPenetration", 1) },
		{ 546, ("addDPS", 1) }, { 547, ("StopPettingAnimal", 0) }, { 548, ("IsItemSlotUnlockedAndUsable", 1) }, { 549, ("MinionNPCTargetAim", 1) },
		{ 550, ("ApplyManaRegenerationDelay", 0) }, { 551, ("SetImmuneTimeForAllTypes", 1) }, { 552, ("QuickMana", 0) }, { 553, ("AnyoneToSpectate", 0) },
		{ 554, ("useVoidBag", 0) }, { 555, ("TryingToUseItem", 0) }, { 556, ("ForceForwardCursor", 1) }, { 557, ("ForceSmartSelectCursor", 1) },
		{ 558, ("RotateRelativePoint", 2) }, { 559, ("UpdateMaxTurrets", 0) },
		// ABI 34 (player.rs PLAYER_CALL_APPLY_ARMOR_SOUND_AND_DUST ..).
		{ 560, ("ApplyArmorSoundAndDustChanges", 0) }, { 561, ("ApplyMusicBox", 1) }, { 562, ("ApplyShader", 1) }, { 563, ("ArmorSetDye", 0) },
		{ 564, ("CanSpawnWalkingEffects", 0) }, { 565, ("FindItem", 1) }, { 566, ("HarpyCharmEffect", 0) }, { 567, ("SetOrRequestSpectating", 1) },
		{ 568, ("SporeSac", 1) }, { 569, ("VolatileGelatin", 1) }, { 570, ("TryToPoop", 0) }, { 571, ("UpdateBootVisualEffects", 1) },
		{ 572, ("UpdateFishingBobber", 1) }, { 573, ("DoGlassSlipperSparkles", 0) }, { 574, ("UpdateForbiddenSetLock", 0) }, { 575, ("IsThisCenx", 0) },
		{ 576, ("DoEyebrellaRainEffect", 0) }, { 577, ("NebulaLevelup", 1) }, { 578, ("TryConsumingTimerCrit", 2) }, { 579, ("ApplyWilsonBeard", 1) },
		{ 580, ("RefreshInfoAccsFromItemType", 1) }, { 581, ("RefreshMechanicalAccsFromItemType", 1) }, // ABI 34 unit 31: prologue helpers as reflected CALLs
	};

	private static readonly Dictionary<int, MethodInfo> _reflected = new Dictionary<int, MethodInfo>();

	/// The managed method of an entry CALL or a reflected CALL: the one instance method of Player with that name and
	/// parameter count (for an entry, the rewriter's wrapper, so the CALL runs native once the entry is admitted).
	private static MethodInfo ReflectedMethod(int id)
	{
		if (_reflected.TryGetValue(id, out MethodInfo m)) return m;
		(string Name, int Params) target;
		if (id >= CallEntryBase) { if (!ItemEntryMethods.TryGetValue(id - CallEntryBase, out target)) return null; }
		else if (!ReflectedCalls.TryGetValue(id, out target)) return null;
		MethodInfo found = null;
		foreach (MethodInfo candidate in typeof(Player).GetMethods(BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic))
		{
			if (candidate.Name != target.Name || candidate.GetParameters().Length != target.Params) continue;
			if (!InRule(candidate)) continue; // an overload outside the rule (FindItem(List<int>), ...) is never the target
			if (found != null) throw new AmbiguousMatchException("Player." + target.Name + "/" + target.Params);
			found = candidate;
		}
		if (found == null) throw new MissingMethodException("Player", target.Name);
		_reflected[id] = found;
		return found;
	}

	/// Startup (from Ready): every item entry and reflected CALL resolves to exactly one Player method, every item entry
	/// method was wrapped by the rewriter (its managed body <Name>CSharp exists), and every parameter type follows the rule.
	private static bool ItemEntrySelfCheck()
	{
		List<string> problems = new List<string>();
		int entries = 0, reflected = 0;
		foreach (var kv in ItemEntryMethods)
		{
			try
			{
				MethodInfo m = ReflectedMethod(CallEntryBase + kv.Key);
				entries++;
				if (typeof(Player).GetMethod(kv.Value.Name + "CSharp", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public, null, ParameterTypes(m), null) == null) problems.Add(kv.Value.Name + " not wrapped");
				CheckRule(m, problems);
			}
			catch (Exception e) { problems.Add(kv.Value.Name + ": " + e.GetType().Name); }
		}
		foreach (var kv in ReflectedCalls)
		{
			try { CheckRule(ReflectedMethod(kv.Key), problems); reflected++; }
			catch (Exception e) { problems.Add(kv.Value.Name + ": " + e.GetType().Name); }
		}
		Console.WriteLine("[PLAYER] item entries: " + entries + " hooked, " + reflected + " reflected CALLs" + (problems.Count == 0 ? ", ok" : "; problems: " + string.Join("; ", problems)));
		return problems.Count == 0;
	}

	private static bool InRule(MethodInfo m)
	{
		if (m.ReturnType != typeof(void) && SlotInts(m.ReturnType) < 0) return false;
		foreach (ParameterInfo p in m.GetParameters())
		{
			Type t = p.ParameterType.IsByRef ? p.ParameterType.GetElementType() : p.ParameterType;
			if (SlotInts(t) < 0) return false;
		}
		return true;
	}

	private static Type[] ParameterTypes(MethodInfo m)
	{
		ParameterInfo[] ps = m.GetParameters();
		Type[] types = new Type[ps.Length];
		for (int k = 0; k < ps.Length; k++) types[k] = ps[k].ParameterType;
		return types;
	}

	/// ABI 35: entries whose bool parameters travel as one int (the rewriter's PackBools; bit k = the k-th bool parameter).
	private static readonly HashSet<string> PackedBoolMethods = new HashSet<string> { "Hurt/8" };

	private static bool PacksBools(MethodInfo m) => PackedBoolMethods.Contains(m.Name + "/" + m.GetParameters().Length);

	private static void CheckRule(MethodInfo m, List<string> problems)
	{
		int ints = 0, floats = 0, outInts = 0, outFloats = 0;
		bool packed = PacksBools(m), boolSlot = false;
		void Count(Type t, ref int i, ref int f, string where)
		{
			int si = SlotInts(t), sf = SlotFloats(t);
			if (si < 0) problems.Add(m.Name + ": " + where + " type " + t.Name + " is outside the rule");
			else { i += si; f += sf; }
		}
		if (m.ReturnType != typeof(void)) Count(m.ReturnType, ref outInts, ref outFloats, "return");
		foreach (ParameterInfo p in m.GetParameters())
		{
			Type t = p.ParameterType.IsByRef ? p.ParameterType.GetElementType() : p.ParameterType;
			if (packed && t == typeof(bool) && !p.IsOut && !p.ParameterType.IsByRef) { if (!boolSlot) { ints += 1; boolSlot = true; } continue; }
			if (!p.IsOut) Count(t, ref ints, ref floats, p.Name);
			if (p.ParameterType.IsByRef) Count(t, ref outInts, ref outFloats, p.Name);
		}
		if (ints > 7 || floats > 8 || outInts > 8 || outFloats > 8) problems.Add(m.Name + ": too many slots");
	}

	/// The rule's int slots for a type (-1: outside the rule); SlotFloats its float slots.
	private static int SlotInts(Type t)
	{
		if (t == typeof(int) || t == typeof(short) || t == typeof(byte) || t == typeof(sbyte) || t == typeof(ushort) || t == typeof(bool) || t.IsEnum) return 1;
		if (t == typeof(Item) || t == typeof(NPC) || t == typeof(Projectile) || t == typeof(Player.ItemCheckContext)) return 1;
		if (t == typeof(PlayerDeathReason) || t == typeof(Entity) || t == typeof(string)) return 1; // ABI 35: handles
		if (t == typeof(PlayerNPCHitSource)) return 3; // ABI 35: item type, projectile type, handle of Other
		if (t == typeof(double) || t == typeof(Point)) return 2;
		if (t == typeof(Rectangle)) return 4;
		if (t == typeof(float) || t == typeof(Vector2)) return 0;
		return -1;
	}

	private static int SlotFloats(Type t) => t == typeof(float) ? 1 : t == typeof(Vector2) ? 2 : 0;

	/// An entry CALL (id >= 1000) or a reflected CALL (512..): arguments from Ints[1..] / Floats[0..] by the rule, item
	/// rows of the calling pump; the return value and every ref/out parameter back in result Ints / Floats (and the return
	/// value also in IntValue / FloatValue / BoolValue).
	/// Plan 70 8d2e B7: how often each reflected CALL id ran (the QuickMana battery counts CALL 552 per state).
	internal static readonly long[] ReflectedCallCounts = new long[1024];

	private static bool ExecuteReflectedCall(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result)
	{
		if (c.Ints[0] >= 0 && c.Ints[0] < ReflectedCallCounts.Length) ReflectedCallCounts[c.Ints[0]]++;
		MethodInfo m = ReflectedMethod(c.Ints[0]);
		if (m == null) return false;
		int depth = _depth - 1;
		ParameterInfo[] ps = m.GetParameters();
		object[] values = new object[ps.Length];
		int ni = 1, nf = 0;
		bool packed = PacksBools(m), bitsRead = false;
		int bits = 0, bitIndex = 0;
		for (int k = 0; k < ps.Length; k++)
		{
			Type t = ps[k].ParameterType.IsByRef ? ps[k].ParameterType.GetElementType() : ps[k].ParameterType;
			if (ps[k].IsOut) { values[k] = t.IsValueType ? Activator.CreateInstance(t) : null; continue; }
			if (packed && t == typeof(bool) && !ps[k].ParameterType.IsByRef)
			{
				if (!bitsRead) { bits = c.Ints[ni++]; bitsRead = true; }
				values[k] = ((bits >> bitIndex++) & 1) != 0;
				continue;
			}
			if (!ReadValue(p, t, ref c, ref ni, ref nf, depth, out values[k])) return false;
		}
		// Step 1d part 8: CALL 517 runs its split body (PlayerInstrumentCalls.cs); its sounds are queued as CALL 865.
		if (c.Ints[0] == InstrumentCall.PlayInstruments) { PlayInstrumentsSplit(p, (Item)values[0]); return true; }
		object ret = m.Invoke(p, values);
		int oi = 0, of = 0;
		if (m.ReturnType != typeof(void))
		{
			WriteValue(m.ReturnType, ret, result, ref oi, ref of);
			if (m.ReturnType == typeof(bool)) { result->BoolValue = B((bool)ret); result->IntValue = (bool)ret ? 1 : 0; }
			else if (m.ReturnType == typeof(float)) result->FloatValue = (float)ret;
			else if (m.ReturnType == typeof(int)) result->IntValue = (int)ret;
		}
		for (int k = 0; k < ps.Length; k++)
		{
			if (!ps[k].ParameterType.IsByRef) continue;
			WriteValue(ps[k].ParameterType.GetElementType(), values[k], result, ref oi, ref of);
		}
		InvalidateContext(); NpcBridge.InvalidateContext();
		return true;
	}

	private static bool ReadValue(Player p, Type t, ref NativeNpcCommand c, ref int ni, ref int nf, int depth, out object value)
	{
		value = null;
		int si = SlotInts(t), sf = SlotFloats(t);
		if (si < 0 || ni + si > 8 || nf + sf > 8) return false;
		if (t == typeof(float)) { value = c.Floats[nf++]; return true; }
		if (t == typeof(Vector2)) { value = new Vector2(c.Floats[nf], c.Floats[nf + 1]); nf += 2; return true; }
		if (t == typeof(Rectangle)) { value = new Rectangle(c.Ints[ni], c.Ints[ni + 1], c.Ints[ni + 2], c.Ints[ni + 3]); ni += 4; return true; }
		if (t == typeof(Point)) { value = new Point(c.Ints[ni], c.Ints[ni + 1]); ni += 2; return true; }
		if (t == typeof(double)) { value = BitConverter.Int64BitsToDouble((long)(((ulong)(uint)c.Ints[ni + 1] << 32) | (uint)c.Ints[ni])); ni += 2; return true; }
		if (t == typeof(PlayerNPCHitSource)) { value = new PlayerNPCHitSource(c.Ints[ni], c.Ints[ni + 1], ArgObjectAt(c.Ints[ni + 2]) as string); ni += 3; return true; }
		int v = c.Ints[ni++];
		if (t == typeof(bool)) value = v != 0;
		else if (t == typeof(int)) value = v;
		else if (t == typeof(short)) value = (short)v;
		else if (t == typeof(byte)) value = (byte)v;
		else if (t == typeof(sbyte)) value = (sbyte)v;
		else if (t == typeof(ushort)) value = (ushort)v;
		else if (t.IsEnum) value = Enum.ToObject(t, v);
		else if (t == typeof(Item)) value = ItemAtRow(p, v, depth);
		else if (t == typeof(NPC)) value = v >= 0 && v < Main.maxNPCs ? Main.npc[v] : null;
		else if (t == typeof(Projectile)) value = v >= 0 && v < Main.maxProjectiles ? Main.projectile[v] : null;
		else if (t == typeof(Player.ItemCheckContext)) value = new Player.ItemCheckContext { SkipItemConsumption = v != 0 };
		else if (t == typeof(PlayerDeathReason) || t == typeof(Entity) || t == typeof(string)) value = ArgObjectAt(v);
		else return false;
		return true;
	}

	private static void WriteValue(Type t, object value, NativePlayerHostResult* result, ref int oi, ref int of)
	{
		int ni = oi, nf = of;
		void I(int v) { if (ni < 8) result->Ints[ni++] = v; }
		void F(float v) { if (nf < 8) result->Floats[nf++] = v; }
		WriteValueTo(t, value, I, F);
		oi = ni; of = nf;
	}

	private static void WriteValueTo(Type t, object value, Action<int> I, Action<float> F)
	{
		if (t == typeof(float)) F((float)value);
		else if (t == typeof(Vector2)) { Vector2 v = (Vector2)value; F(v.X); F(v.Y); }
		else if (t == typeof(Rectangle)) { Rectangle r = (Rectangle)value; I(r.X); I(r.Y); I(r.Width); I(r.Height); }
		else if (t == typeof(Point)) { Point q = (Point)value; I(q.X); I(q.Y); }
		else if (t == typeof(double)) { long bits = BitConverter.DoubleToInt64Bits((double)value); I((int)(bits & 0xFFFFFFFF)); I((int)(bits >> 32)); }
		else if (t == typeof(bool)) I((bool)value ? 1 : 0);
		else if (t == typeof(Player.ItemCheckContext)) I(((Player.ItemCheckContext)value).SkipItemConsumption ? 1 : 0);
		else if (t == typeof(NPC)) I(value == null ? -1 : ((NPC)value).whoAmI);
		else if (t == typeof(Projectile)) I(value == null ? -1 : ((Projectile)value).whoAmI);
		else if (t == typeof(Item)) I(-1); // never an output of an item entry (checked by the rule)
		else I(Convert.ToInt32(value));
	}

	// ---------------------------------------------------------------------------------------------------------------
	// ABI 33 special CALLs 147..157 (player.rs PLAYER_CALL_CUT_TILES_FOR_ITEM ..).

	private static readonly MethodInfo _cutTiles = typeof(Player).GetMethod("ItemCheck_CutTiles", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _cutIgnore = typeof(Player).GetMethod("ItemCheck_GetTileCutIgnoreList", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _sparkle = typeof(Player).GetMethod("GetSparkleGuitarTarget", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _pickDamage = typeof(Player).GetMethod("GetPickaxeDamage", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);

	private static bool ExecuteItemSpecialCall(Player p, int id, ref NativeNpcCommand c, NativePlayerHostResult* result)
	{
		int depth = _depth - 1;
		int a1 = c.Ints[1], a2 = c.Ints[2];
		switch (id)
		{
			case 147:
			{
				Item item = ItemAtRow(p, a1, depth);
				if (item == null) return false;
				object ignore = _cutIgnore.Invoke(p, new object[] { item });
				_cutTiles.Invoke(p, new object[] { item, new Rectangle(a2, c.Ints[3], c.Ints[4], c.Ints[5]), ignore, c.Ints[6] != 0 });
				InvalidateContext();
				return true;
			}
			case 148:
			{
				object[] args = { null };
				bool found = (bool)_sparkle.Invoke(p, args);
				List<NPC> list = (List<NPC>)args[0];
				SetBool(result, found);
				result->IntValue = list.Count;
				result->Ints[0] = a1 >= 0 && a1 < list.Count ? list[a1].whoAmI : -1;
				return true;
			}
			case 149:
			{
				Item item = ItemAtRow(p, a1, depth) ?? p.HeldItem;
				result->IntValue = p.SpawnMinionOnCursor(p.GetProjectileSource_Item_WithPotentialAmmo(item, a2), c.Ints[3], c.Ints[4], c.Ints[5], c.Floats[0], new Vector2(c.Floats[1], c.Floats[2]), new Vector2(c.Floats[3], c.Floats[4]));
				InvalidateContext();
				return true;
			}
			case 150:
				if (!WorldGen.InWorld(a1, a2)) return false;
				result->IntValue = (int)_pickDamage.Invoke(p, new object[] { a1, a2, c.Ints[3], c.Ints[4], Main.tile[a1, a2] });
				return true;
			case 151:
			{
				Item best = p.GetBestPickaxe();
				result->IntValue = InventorySlotOf(p, best);
				return true;
			}
			case 152: { Item item = ItemAtRow(p, a1, depth); if (item == null) return false; item.TurnToAir(); return true; }
			case 153: { Item item = ItemAtRow(p, a1, depth); if (item == null) return false; item.SetDefaults(a2); return true; }
			case 154: if (a1 < 0 || a1 >= p.inventory.Length) return false; p.inventory[a1] = new Item(); return true;
			case 155: { Item item = ItemAtRow(p, a1, depth); if (item == null) return false; p.lastVisualizedSelectedItem = item.Clone(); return true; }
			case 156: Main.mouseItem = p.inventory[p.selectedItem].Clone(); return true;
			case 157: { Item item = ItemAtRow(p, a1, depth); if (item == null) return false; SetBool(result, item.IsNotTheSameAs(p.lastVisualizedSelectedItem)); return true; }
			default: return false;
		}
	}
}
