using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.GameContent;
using Terraria.GameContent.Creative;
using Terraria.GameContent.Drawing;
using Terraria.GameContent.Events;
using Terraria.ID;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// Plan 59 ABI 38 step 4: the C# host side of the world item pump. Not hooked into WorldItem.UpdateItem yet (step 5).
// The command dispatch is in ItemCalls.cs. This file holds the P/Invoke declarations, the repr(C) mirrors, the per-tick
// packing (input, NPC view, player view, pending-transfer bitset, the Main.item table) and the pump loop for one item.
//
// Pump loop (one entry): start -> for every command: write the native stream into Main.rand, run the command (ItemCalls),
// read Main.rand back into the host result, resume -> DONE: write Main.rand, apply the dirty rows and the slot lock.
// A failure restores the item's row and Main.rand from the copies taken at the start; the table is repacked next time.
//
// ItemState (808 bytes, repr(C), align 8) is held as a byte block: the offsets below are the Rust field offsets (see
// pump.rs `ItemState`): rng at 84 (228 bytes), item at 312 (360), dirty at 672 (ItemRowSet, 7 u64), owner at 780.
internal struct NativeItemNpcRow
{
	public byte Active, TownLike, KillCredit, Reserved;
	public int NpcType, Direction;
}

internal struct NativeItemPlayerRow
{
	public byte Active, Dead, ZoneDesert, GoldRing, ManaMagnet, LifeMagnet, TreasureMagnet, FarPickup;
	public int Team;
	public float X, Y;
	public int Width, Height;
}

/// `WorldItemC`: the record and the Entity/WorldItem scalars of one `Main.item` row.
internal unsafe struct NativeItemWorld
{
	public NativeItemRecord Inner;
	public float PosX, PosY, VelX, VelY;
	public int Width, Height, WhoAmI, Wet, WetCount, LavaWet, HoneyWet, ShimmerWet, BeingGrabbed, OnConveyor, Shimmered;
	public float ShimmerTime;
	public int Instanced, TimeSinceItemSpawned, PlayerReservedFor, TimeSinceReserved, TimeToKeepReservation;
	public int GrabDelayPlayer, GrabDelayTime, EnemyGrabDelayTime;
}

/// One operation of the grab's pickup queue (`grab_pickup.rs` PickOp: 24 bytes of header, the record at 24; the stride is the
/// layout's `_pickOpSize`). `Ints[0]` is the effect kind of a PK_EFFECT operation.
[StructLayout(LayoutKind.Sequential, Pack=1)]
internal unsafe struct NativePickOp
{
	internal int Kind;
	internal fixed int Ints[5];
	internal NativeItemRecord Record;
}

/// `ItemHostResult` (668 bytes): the host's answer to one command.
[StructLayout(LayoutKind.Sequential, Pack=1)]
internal unsafe struct NativeItemHostResult
{
	public int Status;
	public int IntValue;
	public float FloatValue;
	public byte BoolValue;
	public byte RecordChanged;
	public fixed byte Reserved[2];
	public fixed int Ints[8];
	public fixed float Floats[8];
	public NativeItemWorld Item;
	public NativeNpcRng Rng;
}

/// `ItemWorldInput` (88 bytes): the per-tick scalars of the item physics.
internal unsafe struct NativeItemWorldInput
{
	public int NetMode, MyPlayer, MaxTilesX, MaxTilesY, GameUpdateCount, DayRate;
	public int LocalSpawnX, LocalSpawnY, WorldSpawnX, WorldSpawnY;
	public float MaxRaining;
	public ulong Flags;
	public fixed int Reserved[4];
	public double WorldSurfaceY, RockLayer;
}

internal static unsafe class ItemBridge
{
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_item_layout(int* sizes, int cap);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_item_set_npc_view(NativeItemNpcRow* rows, int count, int rowSize, uint version);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_item_set_player_view(NativeItemPlayerRow* rows, int count, int rowSize, uint version);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_item_set_pending_transfers(uint* words, int count, uint version);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_item_update_start(NativeNpcCommand* args, NativeItemWorldInput* input, NativeNpcRng* rng, NativeItemWorld* items, int count, byte* state, NativeNpcCommand* command);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_item_find_owner_start(NativeNpcCommand* args, NativeItemWorldInput* input, NativeNpcRng* rng, NativeItemWorld* items, int count, byte* state, NativeNpcCommand* command);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_item_update_resume(byte* state, NativeItemHostResult* host, NativeItemWorldInput* input, NativeItemWorld* items, int count, byte* stateOut, NativeNpcCommand* command);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_item_grab_start(NativeNpcCommand* args, NativeItemWorld* items, int count, NativeItemRecord* inv, int invCount, byte* pick, byte* state, NativeNpcCommand* command);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_item_grab_resume(byte* state, NativeItemHostResult* host, NativeItemWorld* items, int count, NativeItemRecord* inv, int invCount, byte* pick, byte* stateOut, NativeNpcCommand* command);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_item_grab_layout(int* outValues, int cap);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_item_update_route(int entry);
	[DllImport("terraria_rs", CallingConvention=CallingConvention.Cdecl)] private static extern int trs_item_find_owner_route(int entry);

	internal const int TableRows = 400, NpcRows = 200, PlayerRows = 255;
	internal const int StateBytes = 824, StateRngOffset = 84, StateItemOffset = 312, StateSlotLockOffset = 16, StateDirtyOffset = 672, ItemRowSetBytes = 56;
	internal const int EntryUpdateItem = 784, EntryFindOwner = 800, EntryGrabItems = 801; // item_entry(49, 0), item_entry(50, 0), item_entry(50, 1) (plan 72 10b-8: GrabItems)
	internal const uint ViewVersion = 1, PlayerViewVersion = 2;
	private const int PendingWords = (TableRows + 31) / 32;
	private const int MaxSteps = 256;
	// Expected layout (trs_item_layout): ItemCommand, ItemState, ItemHostResult, WorldItemC, ItemWorldInput, ItemRowSet,
	// NpcRowC, PlayerRowC.
	private static readonly int[] ExpectedLayout = { 68, StateBytes, 668, 360, 88, ItemRowSetBytes, 12, 28 };

	private static int _ready = -1; // -1 not checked, 0 refused, 1 ready
	private static bool _checking;  // the self-check runs under the layout check (RunEntry is allowed then)
	private static bool _busy;
	private static long _tick = -1;
	private static long _failures;
	// ABI 38 step 5: ITEM_LIVE=1 routes WorldItem.UpdateItem and FindOwner through the pump (rewriter mode item-live). It
	// needs the native tile grid (TILE_GRID_SHADOW=1): without it Ready refuses and the items stay managed. It also turns on
	// the self-check, so the live route never runs unchecked.
	private static readonly bool LiveEnv = PortDiagEnv.Get("ITEM_LIVE") == "1";
	private static readonly bool _selfCheckRequested = PortDiagEnv.Get("ITEM_PUMP_SELFCHECK") == "1" || LiveEnv;
	// Managed code changed Main.item outside the pump (NewItem, pickups, net receive, a managed fallback): the next pump call
	// repacks the table. The per-tick views (input, NPCs, players, pending transfers) are kept until the tick changes.
	private static bool _tableStale;
	// ABI 38 step 5b: the managed rows the run wrote before a failure (a NET_SEND or GET_SHIMMERED flush), with their
	// managed state before the flush. A failed run restores them in reverse; a DONE clears them.
	private static readonly List<KeyValuePair<int, NativeItemWorld>> _journal = new List<KeyValuePair<int, NativeItemWorld>>();

	/// True when the item hooks may route through the pump: ITEM_LIVE=1 and not inside the self-check (whose managed copy
	/// must run managed).
	internal static bool Live => LiveEnv && !_checking;
	internal static bool Checking => _checking;

	private static NativeItemWorld* _table;
	private static NativeItemWorld* _before;
	private static NativeItemWorldInput* _input;
	private static NativeItemNpcRow* _npcs;
	private static NativeItemPlayerRow* _players;
	private static uint* _pending;
	private static NativeNpcCommand* _args;
	private static NativeNpcCommand* _command;
	private static NativeItemHostResult* _host;
	private static NativeNpcRng* _rng;
	private static byte* _state;

	/// The state block's item row (a copy of the pump's `ItemState.item`), as a managed item for the command dispatch.
	internal static WorldItem StateItem(byte* state)
	{
		WorldItem w = new WorldItem();
		UnpackRow(w, ref *(NativeItemWorld*)(state + StateItemOffset));
		return w;
	}

	// ---------------------------------------------------------------------------------------------------------------
	// Load check and self-check.

	private static bool _startupDone;

	/// The oracle's first tick with a world (Oracle.Tick): Ready, once. A default run never reaches the player's Ready
	/// (PLAYER_LIVE routes it), so the item check does not depend on the player module.
	internal static void StartupOnce()
	{
		LootBridge.StartupOnce();
		DropBridge.StartupOnce();
		ShopBridge.StartupOnce();
		if (_startupDone) return;
		_startupDone = true;
		Ready();
	}

	/// True when the bridge may run entries: the layout matches and, under ITEM_PUMP_SELFCHECK=1, the self-check passed.
	/// Prints one `[ITEM]` line each time it decides. Called from ItemRecordBridge.SelfCheck once that check passes.
	internal static bool Ready()
	{
		if (_ready >= 0) return _ready == 1;
		_ready = 0;
		try
		{
			if (LiveEnv && !PortDiagEnv.TileGridShadow)
			{
				Console.WriteLine("[ITEM] ITEM_LIVE=1 needs TILE_GRID_SHADOW=1 (the native tile grid is absent); the items stay managed");
				return false;
			}
			int* sizes = stackalloc int[8];
			int n = trs_item_layout(sizes, 8);
			bool same = n == 8;
			for (int k = 0; same && k < 8; k++) same = sizes[k] == ExpectedLayout[k];
			same &= sizeof(NativeNpcCommand) == ExpectedLayout[0] && sizeof(NativeItemWorld) == ExpectedLayout[3] && sizeof(NativeItemHostResult) == ExpectedLayout[2]
				&& sizeof(NativeItemWorldInput) == ExpectedLayout[4] && sizeof(NativeItemNpcRow) == ExpectedLayout[6] && sizeof(NativeItemPlayerRow) == ExpectedLayout[7];
			if (!same)
			{
				Console.WriteLine("[ITEM] layout mismatch: native n=" + n + " sizes=" + string.Join("/", sizes == null ? new int[0] : new[] { sizes[0], sizes[1], sizes[2], sizes[3], sizes[4], sizes[5], sizes[6], sizes[7] })
					+ " managed=" + sizeof(NativeNpcCommand) + "/" + StateBytes + "/" + sizeof(NativeItemHostResult) + "/" + sizeof(NativeItemWorld) + "/" + sizeof(NativeItemWorldInput) + "/" + ItemRowSetBytes + "/" + sizeof(NativeItemNpcRow) + "/" + sizeof(NativeItemPlayerRow) + "; the item stays managed");
				return false;
			}
			Allocate();
			Console.WriteLine("[ITEM] layout ok: command=68 state=824 host=668 row=360 input=88 rowset=56 npc=12 player=28");
			_checking = true;
			bool ok;
			try { ok = !_selfCheckRequested || SelfCheck(); }
			finally { _checking = false; }
			if (!ok) return false;
			_ready = 1;
			Console.WriteLine("[ITEM] ready=1 (update entry route " + trs_item_update_route(EntryUpdateItem) + ", owner route " + trs_item_find_owner_route(EntryFindOwner) + ")");
			return true;
		}
		catch (Exception e)
		{
			Console.WriteLine("[ITEM] startup failed, the item stays managed: " + e.GetType().Name + ": " + e.Message);
			_ready = 0;
			return false;
		}
	}

	private static void Allocate()
	{
		if (_table != null) return;
		_table = (NativeItemWorld*)Marshal.AllocHGlobal(sizeof(NativeItemWorld) * TableRows);
		_before = (NativeItemWorld*)Marshal.AllocHGlobal(sizeof(NativeItemWorld));
		_input = (NativeItemWorldInput*)Marshal.AllocHGlobal(sizeof(NativeItemWorldInput));
		_npcs = (NativeItemNpcRow*)Marshal.AllocHGlobal(sizeof(NativeItemNpcRow) * NpcRows);
		_players = (NativeItemPlayerRow*)Marshal.AllocHGlobal(sizeof(NativeItemPlayerRow) * PlayerRows);
		_pending = (uint*)Marshal.AllocHGlobal(sizeof(uint) * PendingWords);
		_args = (NativeNpcCommand*)Marshal.AllocHGlobal(sizeof(NativeNpcCommand));
		_command = (NativeNpcCommand*)Marshal.AllocHGlobal(sizeof(NativeNpcCommand));
		_host = (NativeItemHostResult*)Marshal.AllocHGlobal(sizeof(NativeItemHostResult));
		_rng = (NativeNpcRng*)Marshal.AllocHGlobal(sizeof(NativeNpcRng));
		_state = (byte*)Marshal.AllocHGlobal(StateBytes);
	}

	/// Checks one synthetic falling item: the managed `UpdateItem` on one copy, the pump on an identical copy. The row,
	/// the fall and Main.rand must agree. Main.item[slot] and Main.rand are restored afterwards.
	private static bool SelfCheck()
	{
		UnifiedRandom rand = Main.rand;
		int[] saved = new int[56];
		if (!UnifiedRandomBridge.ReadManagedState(rand, out uint savedInext, saved))
		{
			Console.WriteLine("[ITEM] pump self-check FAIL (Main.rand state unreadable)");
			return false;
		}
		int slot = -1;
		for (int k = TableRows - 1; k >= 0 && slot < 0; k--)
			if (Main.item[k] == null || !Main.item[k].active) slot = k;
		if (slot < 0)
		{
			Console.WriteLine("[ITEM] pump self-check FAIL (no free slot)");
			return false;
		}
		WorldItem keep = Main.item[slot];
		bool ok = false;
		string detail = "";
		UnifiedRandomBridge.BeginSuppressed();
		try
		{
			WorldItem a = SyntheticDrop(slot), b = SyntheticDrop(slot);
			float startY = a.position.Y;
			UnifiedRandomBridge.WriteManagedState(rand, savedInext, saved);
			Main.item[slot] = a;
			a.UpdateItem(slot);
			NativeItemWorld expect = default, got = default;
			PackRow(a, ref expect);
			NativeNpcRng expectRng = NpcBridge.ReadRng();

			UnifiedRandomBridge.WriteManagedState(rand, savedInext, saved);
			Main.item[slot] = b;
			_tick = -1;
			bool native = RunEntry(EntryUpdateItem, slot, 0);
			PackRow(Main.item[slot], ref got);
			NativeNpcRng gotRng = NpcBridge.ReadRng();
			bool rowSame, rngSame;
			unsafe
			{
				rowSame = SameRow(&expect, &got);
				rngSame = SameRng(&expectRng, &gotRng);
			}
			bool fell = expect.PosY != startY;
			ok = native && rowSame && rngSame && fell;
			detail = "native=" + native + " row=" + (rowSame ? "same" : "differs") + " rng=" + (rngSame ? "same" : "differs") + " fell=" + fell
				+ " y=" + startY + "->" + expect.PosY + " slot=" + slot;
		}
		catch (Exception e)
		{
			detail = e.GetType().Name + ": " + e.Message;
		}
		finally
		{
			Main.item[slot] = keep;
			UnifiedRandomBridge.WriteManagedState(rand, savedInext, saved);
			UnifiedRandomBridge.EndSuppressed();
			_tick = -1;
		}
		Console.WriteLine(ok ? "[ITEM] pump self-check ok (" + detail + ")" : "[ITEM] pump self-check FAIL (" + detail + ")");
		return ok;
	}

	private static WorldItem SyntheticDrop(int slot)
	{
		WorldItem w = new WorldItem();
		w.inner.SetDefaults(ItemID.DirtBlock);
		w.inner.stack = 1;
		w.whoAmI = slot;
		w.width = 16;
		w.height = 16;
		w.position = new Vector2(Main.maxTilesX * 8f, 40 * 16f);
		w.velocity = Vector2.Zero;
		w.playerIndexTheItemIsReservedFor = 255;
		w.timeSinceItemSpawned = 0;
		return w;
	}

	// ---------------------------------------------------------------------------------------------------------------
	// Per-tick packing: once per tick (keyed on Main.GameUpdateCount), or whenever the table was invalidated.

	/// Managed code changed Main.item outside the pump: the next pump call repacks the table (cheap: a flag; the table is
	/// packed once per flag, not once per call).
	internal static void InvalidateTick() => _tableStale = true;

	private static void TickPack()
	{
		if (_tick != Main.GameUpdateCount)
		{
			PackInput();
			PackNpcs();
			PackPlayers();
			PackPending();
			PackTable(-1);
			_tick = Main.GameUpdateCount;
			_tableStale = false;
			return;
		}
		if (!_tableStale) return;
		PackPending();
		PackTable(-1);
		_tableStale = false;
	}

	private static void PackInput()
	{
		NativeItemWorldInput* i = _input;
		*i = default;
		i->NetMode = Main.netMode;
		i->MyPlayer = Main.myPlayer;
		i->MaxTilesX = Main.maxTilesX;
		i->MaxTilesY = Main.maxTilesY;
		i->GameUpdateCount = (int)Main.GameUpdateCount;
		i->DayRate = Main.dayRate;
		i->LocalSpawnX = Main.LocalPlayer.SpawnX;
		i->LocalSpawnY = Main.LocalPlayer.SpawnY;
		i->WorldSpawnX = Main.spawnTileX;
		i->WorldSpawnY = Main.spawnTileY;
		i->MaxRaining = Main.maxRaining;
		ulong flags = 0;
		if (Main.dayTime) flags |= 1UL << 0;   // ITEM_WORLD_DAY_TIME
		if (Main.expertMode) flags |= 1UL << 1; // ITEM_WORLD_EXPERT
		if (Main.remixWorld) flags |= 1UL << 2; // ITEM_WORLD_REMIX
		ItemDefaultsBridge.PushWorldConditions();
		if (Main.isThereAWorldSurface) flags |= 1UL << 3; // ITEM_WORLD_WORLD_SURFACE
		if (Main.raining) flags |= 1UL << 4;    // ITEM_WORLD_RAINING
		if (DD2Event.Ongoing) flags |= 1UL << 5; // ITEM_WORLD_DD2_ONGOING
		i->Flags = flags;
		i->WorldSurfaceY = Main.worldSurface;
		i->RockLayer = Main.rockLayer;
	}

	private static void PackNpcs()
	{
		int count = Math.Min(Main.maxNPCs, NpcRows);
		for (int n = 0; n < count; n++)
		{
			NPC npc = Main.npc[n];
			NativeItemNpcRow r = default;
			if (npc != null && npc.active)
			{
				r.Active = 1;
				r.NpcType = npc.type;
				r.Direction = npc.direction;
				r.TownLike = npc.isLikeATownNPC ? (byte)1 : (byte)0;
				r.KillCredit = npc.IsNPCValidForBestiaryKillCredit() ? (byte)1 : (byte)0;
			}
			_npcs[n] = r;
		}
		if (trs_item_set_npc_view(_npcs, count, sizeof(NativeItemNpcRow), ViewVersion) != 0)
			throw new InvalidOperationException("trs_item_set_npc_view refused");
	}

	private static void PackPlayers()
	{
		for (int k = 0; k < PlayerRows; k++)
		{
			Player p = Main.player[k];
			NativeItemPlayerRow r = default;
			if (p != null)
			{
				r.Active = p.active ? (byte)1 : (byte)0;
				r.Dead = p.dead ? (byte)1 : (byte)0;
				r.ZoneDesert = p.ZoneDesert ? (byte)1 : (byte)0;
				r.GoldRing = p.goldRing ? (byte)1 : (byte)0;
				r.ManaMagnet = p.manaMagnet ? (byte)1 : (byte)0;
				r.LifeMagnet = p.lifeMagnet ? (byte)1 : (byte)0;
				r.TreasureMagnet = p.treasureMagnet ? (byte)1 : (byte)0;
				bool far = p.difficulty == 3 && CreativePowerManager.Instance.GetPower<CreativePowers.FarPlacementRangePower>().IsEnabledForPlayer(k);
				r.FarPickup = far ? (byte)1 : (byte)0;
				r.Team = p.team;
				r.X = p.position.X;
				r.Y = p.position.Y;
				r.Width = p.width;
				r.Height = p.height;
			}
			_players[k] = r;
		}
		if (trs_item_set_player_view(_players, PlayerRows, sizeof(NativeItemPlayerRow), PlayerViewVersion) != 0)
			throw new InvalidOperationException("trs_item_set_player_view refused");
	}

	private static void PackPending()
	{
		for (int w = 0; w < PendingWords; w++) _pending[w] = 0;
		for (int r = 0; r < TableRows; r++)
		{
			WorldItem item = Main.item[r];
			if (item != null && EmergencyStacking.HasPendingTransferInvolving(item)) _pending[r >> 5] |= 1u << (r & 31);
		}
		if (trs_item_set_pending_transfers(_pending, PendingWords, ViewVersion) != 0)
			throw new InvalidOperationException("trs_item_set_pending_transfers refused");
	}

	/// Packs the table rows; `exceptSlot` (-1 for none) is left as the caller has it (the item in the pump is air there).
	private static void PackTable(int exceptSlot)
	{
		for (int r = 0; r < TableRows; r++)
		{
			if (r == exceptSlot) continue;
			PackRow(Main.item[r], ref *(_table + r));
		}
	}

	/// The GET_SHIMMERED service: the dirty rows go to managed first, then every other row is repacked (the service may
	/// create items in managed code).
	internal static void RepackTableExcept(int exceptSlot, byte* state)
	{
		FlushDirtyRows(state);
		PackTable(exceptSlot);
	}

	// ---------------------------------------------------------------------------------------------------------------
	// Row conversion (Main.item[r] <-> WorldItemC).

	internal static void PackRow(WorldItem w, ref NativeItemWorld r)
	{
		if (w == null) w = new WorldItem();
		ItemRecordBridge.Pack(w.inner, ref r.Inner);
		r.PosX = w.position.X;
		r.PosY = w.position.Y;
		r.VelX = w.velocity.X;
		r.VelY = w.velocity.Y;
		r.Width = w.width;
		r.Height = w.height;
		r.WhoAmI = w.whoAmI;
		r.Wet = w.wet ? 1 : 0;
		r.WetCount = w.wetCount;
		r.LavaWet = w.lavaWet ? 1 : 0;
		r.HoneyWet = w.honeyWet ? 1 : 0;
		r.ShimmerWet = w.shimmerWet ? 1 : 0;
		r.BeingGrabbed = w.beingGrabbed ? 1 : 0;
		r.OnConveyor = w.onConveyor ? 1 : 0;
		r.Shimmered = w.shimmered ? 1 : 0;
		r.ShimmerTime = w.shimmerTime;
		r.Instanced = w.instanced ? 1 : 0;
		r.TimeSinceItemSpawned = w.timeSinceItemSpawned;
		r.PlayerReservedFor = w.playerIndexTheItemIsReservedFor;
		r.TimeSinceReserved = w.timeSinceTheItemHasBeenReservedForSomeone;
		r.TimeToKeepReservation = w.timeToKeepReservation;
		r.GrabDelayPlayer = w.grabDelayPlayer;
		r.GrabDelayTime = w.grabDelayTime;
		r.EnemyGrabDelayTime = w.enemyGrabDelayTime;
	}

	internal static void UnpackRow(WorldItem w, ref NativeItemWorld r)
	{
		ItemRecordBridge.Apply(w.inner, ref r.Inner);
		w.position = new Vector2(r.PosX, r.PosY);
		w.velocity = new Vector2(r.VelX, r.VelY);
		w.width = r.Width;
		w.height = r.Height;
		w.whoAmI = r.WhoAmI;
		w.wet = r.Wet != 0;
		w.wetCount = (byte)r.WetCount;
		w.lavaWet = r.LavaWet != 0;
		w.honeyWet = r.HoneyWet != 0;
		w.shimmerWet = r.ShimmerWet != 0;
		w.beingGrabbed = r.BeingGrabbed != 0;
		w.onConveyor = r.OnConveyor != 0;
		w.shimmered = r.Shimmered != 0;
		w.shimmerTime = r.ShimmerTime;
		w.instanced = r.Instanced != 0;
		w.timeSinceItemSpawned = r.TimeSinceItemSpawned;
		w.playerIndexTheItemIsReservedFor = r.PlayerReservedFor;
		w.timeSinceTheItemHasBeenReservedForSomeone = r.TimeSinceReserved;
		w.timeToKeepReservation = r.TimeToKeepReservation;
		w.grabDelayPlayer = r.GrabDelayPlayer;
		w.grabDelayTime = r.GrabDelayTime;
		w.enemyGrabDelayTime = r.EnemyGrabDelayTime;
	}

	internal static bool SameRow(NativeItemWorld* a, NativeItemWorld* b)
	{
		return ItemRecordBridge.FirstDifference(&a->Inner, &b->Inner) == null
			&& a->PosX == b->PosX && a->PosY == b->PosY && a->VelX == b->VelX && a->VelY == b->VelY
			&& a->Width == b->Width && a->Height == b->Height && a->WhoAmI == b->WhoAmI
			&& a->Wet == b->Wet && a->WetCount == b->WetCount && a->LavaWet == b->LavaWet && a->HoneyWet == b->HoneyWet
			&& a->ShimmerWet == b->ShimmerWet && a->BeingGrabbed == b->BeingGrabbed && a->OnConveyor == b->OnConveyor
			&& a->Shimmered == b->Shimmered && a->ShimmerTime == b->ShimmerTime && a->Instanced == b->Instanced
			&& a->TimeSinceItemSpawned == b->TimeSinceItemSpawned && a->PlayerReservedFor == b->PlayerReservedFor
			&& a->TimeSinceReserved == b->TimeSinceReserved && a->TimeToKeepReservation == b->TimeToKeepReservation
			&& a->GrabDelayPlayer == b->GrabDelayPlayer && a->GrabDelayTime == b->GrabDelayTime && a->EnemyGrabDelayTime == b->EnemyGrabDelayTime;
	}

	internal static bool SameRng(NativeNpcRng* a, NativeNpcRng* b)
	{
		if (a->Inext != b->Inext) return false;
		for (int k = 0; k < 56; k++) if (a->SeedArray[k] != b->SeedArray[k]) return false;
		return true;
	}

	/// A one-line description of a pre-run item for a failure report (the item, its box, and the tile under its centre).
	private static string Describe(WorldItem w)
	{
		if (w == null) return "(null)";
		int tx = (int)((w.position.X + w.width / 2f) / 16f), ty = (int)((w.position.Y + w.height / 2f) / 16f);
		string tile = tx >= 0 && ty >= 0 && tx < Main.maxTilesX && ty < Main.maxTilesY && Main.tile[tx, ty] != null
			? "tile(" + tx + "," + ty + ")=type " + Main.tile[tx, ty].type + " active " + Main.tile[tx, ty].active() + " liquid " + Main.tile[tx, ty].liquid + " slope " + Main.tile[tx, ty].slope()
			: "tile out of range";
		return "[item type=" + w.inner.type + " stack=" + w.inner.stack + " pos=" + w.position.X + "," + w.position.Y + " vel=" + w.velocity.X + "," + w.velocity.Y
			+ " size=" + w.width + "x" + w.height + " wet=" + w.wet + " lava=" + w.lavaWet + " honey=" + w.honeyWet + " shimmerWet=" + w.shimmerWet
			+ " shimmered=" + w.shimmered + " reserved=" + w.playerIndexTheItemIsReservedFor + " spawned=" + w.timeSinceItemSpawned + " instanced=" + w.instanced
			+ " grabbed=" + w.beingGrabbed + " onConveyor=" + w.onConveyor + " " + tile + "]";
	}

	/// Main.item[r] takes the table row (a null slot gets a new item).
	private static void ApplyRow(int r, NativeItemWorld* row)
	{
		if (Main.item[r] == null) Main.item[r] = new WorldItem();
		UnpackRow(Main.item[r], ref *row);
	}

	/// Writes the dirty rows of the state back to managed items, then clears the set. Each row's managed state is journaled
	/// first, so a failure after this flush can restore it.
	internal static void FlushDirtyRows(byte* state)
	{
		ulong* dirty = (ulong*)(state + StateDirtyOffset);
		for (int r = 0; r < TableRows; r++)
		{
			if (dirty[r >> 6] == 0) { r |= 63; continue; } // step 11f: no dirty row in this word
			if ((dirty[r >> 6] & (1UL << (r & 63))) == 0) continue;
			NativeItemWorld before = default;
			PackRow(Main.item[r], ref before);
			_journal.Add(new KeyValuePair<int, NativeItemWorld>(r, before));
			ApplyRow(r, &_table[r]);
		}
		for (int w = 0; w < ItemRowSetBytes / 8; w++) dirty[w] = 0;
	}

	/// Before a NET_SEND (ItemCalls): the dirty rows go to managed, and the state's item goes to Main.item[slot]. The table
	/// holds the item as air at its slot until DONE, while SendData reads Main.item (SyncItem after a combine's merge, or
	/// after a TurnToAir).
	internal static void FlushForSend(int slot, byte* state)
	{
		FlushDirtyRows(state);
		if (Main.item[slot] == null) Main.item[slot] = new WorldItem();
		UnpackRow(Main.item[slot], ref *(NativeItemWorld*)(state + StateItemOffset));
	}

	// ---------------------------------------------------------------------------------------------------------------
	// The pump loop.

	/// Routes `entry` (the item physics or FindOwner) for `slot` through the native pump. `arg` is FindOwner's force flag
	/// (ignored for the physics). True when the pump finished (DONE) and its rows, slot lock and RNG are written back.
	/// False when the item did not run natively: nothing of the item was committed (its row and RNG are restored).
	internal static bool RunEntry(int entry, int slot, int arg)
	{
		if (!(_checking || Ready())) { ItemCensus.Declined(); return false; }
		if (_busy || slot < 0 || slot >= TableRows || Main.item[slot] == null) { ItemCensus.Declined(); return false; }
		_busy = true;
		try
		{
			bool owner = entry == EntryFindOwner;
			int phase = ItemCensus.PhaseOf(owner, Main.item[slot]);
			long t0 = ItemCensus.Timing ? Stopwatch.GetTimestamp() : 0;
			bool ok = RunEntryBody(entry, slot, arg);
			ItemCensus.Ran(phase, ok, (ulong)Main.GameUpdateCount, t0);
			return ok;
		}
		finally { _busy = false; }
	}

	/// The FindOwner hook (WorldItem.FindOwner): routes `self` through the owner entry when it is the table's item. True
	/// when the pump ran it (DONE); false leaves the managed body to run.
	internal static bool RunOwner(WorldItem self, bool force)
	{
		int slot = self.whoAmI;
		if (slot < 0 || slot >= TableRows || !ReferenceEquals(Main.item[slot], self)) return false;
		return RunEntry(EntryFindOwner, slot, force ? 1 : 0);
	}

	/// Plan 72 10b-8: `Player.GrabItems(i)` through the world-item pump (entry 801, rust `item/world_grab.rs`). The player's
	/// data are read live here (the call sits at its place in `Player.Update`, so the order is the managed one). True when the
	/// pump ran it to DONE; false leaves the managed body to run (the rows pulled before a failure go back to their copies).
	private static System.Reflection.FieldInfo _grabSpeed, _grabSpeedMax;
	/// Fix 2 (part A): the player's inventory view for the grab: `inventory[0..59]` then `bank4.item[0..40]` (GRAB_VIEW_ROWS = 99),
	/// packed by `PackGrabView` before each grab. The native `ItemSpace` reads it; the managed pickup service repacks it after.
	internal const int GrabViewRows = 99, GrabInventoryRows = 59, GrabBankRows = 40;
	private static NativeItemRecord* _view;
	private static bool _grabFailureLogged;
	/// Fix 2 (part B): the pickup queue of the grab (`grab_pickup.rs` PickQueue), its layout from `trs_item_grab_layout`, and the
	/// player of the grab in flight (the flushes write its rows back).
	private static byte* _pick;
	private static int _pickSize, _pickOpSize, _pickOpsOffset, _pickRecordOffset, _grabInvOffset;
	private static bool _grabLayoutChecked, _grabLayoutOk;
	private static Player _grabPlayer;

	internal static bool RunGrab(Player p, int i)
	{
		if (!(_checking || Ready()) || _busy) { ItemCensus.Declined(); return false; }
		_busy = true;
		try
		{
			_journal.Clear();
			TickPack();
			int flags = 0;
			if (p.goldRing) flags |= 1;
			if (p.manaMagnet) flags |= 2;
			if (p.lifeMagnet) flags |= 4;
			if (p.treasureMagnet) flags |= 8;
			if (p.difficulty == 3 && CreativePowerManager.Instance.GetPower<CreativePowers.FarPlacementRangePower>().IsEnabledForPlayer(p.whoAmI)) flags |= 16;
			if (i == Main.myPlayer) flags |= 32;
			// 64: `itemAnimation <= 0` (the held slot's type is read from the view). 128 is not used (the held item's magic is read from the view).
			if (p.itemAnimation <= 0) flags |= 64;
			if (p.statMana != p.statManaMax2) flags |= 256;
			if (p.preventAllItemPickups) flags |= 512;
			if (p.useVoidBag()) flags |= 1024;
			if (p.IsVoidVaultEnabled) flags |= 2048;
			if (Main.remixWorld) flags |= 4096;
			if (p.inventory.Length != GrabInventoryRows || p.bank4.item.Length != GrabBankRows || !GrabLayoutOk()) { ItemCensus.Declined(); return false; }
			if (_view == null) _view = (NativeItemRecord*)Marshal.AllocHGlobal(sizeof(NativeItemRecord) * GrabViewRows);
			if (_pick == null) _pick = (byte*)Marshal.AllocHGlobal(_pickSize);
			_grabPlayer = p;
			PackGrabView(p);
			*_args = default;
			_args->Kind = (ushort)EntryGrabItems;
			_args->Ints[0] = i; _args->Ints[1] = p.width; _args->Ints[2] = p.height; _args->Ints[3] = flags; _args->Ints[4] = p.selectedItem;
			_args->Floats[0] = p.position.X; _args->Floats[1] = p.position.Y; _args->Floats[2] = p.velocity.X;
			_grabSpeed ??= typeof(Player).GetField("itemGrabSpeed", System.Reflection.BindingFlags.Static | System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Public); // static in pristine (Player.cs 2525)
			_grabSpeedMax ??= typeof(Player).GetField("itemGrabSpeedMax", System.Reflection.BindingFlags.Static | System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Public); // static in pristine (Player.cs 2525)
			_args->Floats[3] = (float)_grabSpeed.GetValue(null); _args->Floats[4] = (float)_grabSpeedMax.GetValue(null);
			*_command = default;
			string why = null;
			int status;
			// Set once a pickup service (ids 10-14: the effect replay, heal, mana, nebula, sync) has started: from then on the managed
			// inventory and items carry pickups, so a failure must not re-run the loop from the top (plan 72 "10b-8 fixes before the next stop").
			bool committed = false;
			try
			{
				status = trs_item_grab_start(_args, _table, TableRows, _view, GrabViewRows, _pick, _state, _command);
				int steps = 0;
				while (status == 0)
				{
					if (_command->Kind == NpcCommandKind.Done)
					{
						FlushGrabView(_state);
						_journal.Clear();
						return true;
					}
					if (++steps > 2000) { why = "too many steps"; break; }
					*_host = default;
					if (_command->Kind == NpcCommandKind.Service && _command->Ints[0] >= 10) committed = true;
					if (!ItemCalls.Execute(0, _command, _host, _state, out why)) break;
					status = trs_item_grab_resume(_state, _host, _table, TableRows, _view, GrabViewRows, _pick, _state, _command);
				}
				why ??= "status " + status + " at command " + _command->Kind;
			}
			catch (Exception e) { why = e.GetType().Name + ": " + e.Message; }
			if (committed)
			{
				// A pickup already reached the managed inventory and items: running the managed GrabItems now would take the same items
				// again. The pump's state is the last good step (a failing step writes nothing), so its rows and view are written back and
				// the rows after the cursor wait for the next tick (the grab runs every tick; nothing is lost). Reported as a normal DONE.
				try { FlushDirtyRows(_state); FlushGrabView(_state); }
				catch (Exception e) { why += " / flush: " + e.GetType().Name; }
				_journal.Clear();
				_tick = -1;
				_failures++;
				GrabFailed(i, why + " (after a pickup service: the rows done so far are kept, the rest waits for the next tick)");
				return true;
			}
			for (int k = _journal.Count - 1; k >= 0; k--)
			{
				NativeItemWorld row = _journal[k].Value;
				ApplyRow(_journal[k].Key, &row);
			}
			_journal.Clear();
			_tick = -1;
			_failures++;
			GrabFailed(i, why);
			return false;
		}
		catch (Exception e)
		{
			// Outside the inner try (the grab's reflection lookups, the argument packing): nothing was pulled yet, so there is no
			// row to restore. Reported as a failure; the player entry then runs the managed body (PlayerUnit61Misc.cs).
			_tick = -1;
			_failures++;
			GrabFailed(i, e.GetType().Name + ": " + e.Message);
			return false;
		}
		finally { _busy = false; }
	}

	/// Fix 2 (part A): the player's inventory and bank4 rows into the grab's view (the same record packer for every row).
	internal static void PackGrabView(Player p)
	{
		for (int k = 0; k < GrabInventoryRows; k++) ItemRecordBridge.Pack(p.inventory[k], ref _view[k]);
		for (int k = 0; k < GrabBankRows; k++) ItemRecordBridge.Pack(p.bank4.item[k], ref _view[GrabInventoryRows + k]);
	}

	/// The grab failure line: logged once (the first failure), counted in `_failures` after that. The view's dirty rows are dropped:
	/// the rows the grab wrote were not yet written back, and the managed fallback runs from the managed inventory.
	private static void GrabFailed(int player, string why)
	{
		ClearGrabDirty(_state);
		if (_grabFailureLogged) return;
		_grabFailureLogged = true;
		Console.WriteLine("[ITEM] native GrabItems failed (player " + player + "): " + why + " (logged once; failures counted in failures=" + _failures + " from here on)");
	}

	/// The grab's layout (`trs_item_grab_layout`): the pick queue's ops at 8, a record at 24 within an op, the view's dirty
	/// set in the state, 24 ops, 99 rows, the record size, and the state size. A mismatch keeps the grab managed.
	internal static bool GrabLayoutOk()
	{
		if (_grabLayoutChecked) return _grabLayoutOk;
		_grabLayoutChecked = true;
		int* v = stackalloc int[9];
		int n = trs_item_grab_layout(v, 9);
		_grabLayoutOk = n == 9 && v[1] == 8 && v[3] == 24 && v[5] == 24 && v[6] == GrabViewRows && v[7] == sizeof(NativeItemRecord) && v[8] == StateBytes && v[2] >= 24 + sizeof(NativeItemRecord);
		if (_grabLayoutOk)
		{
			_pickSize = v[0];
			_pickOpSize = v[2];
			_pickOpsOffset = v[1];
			_pickRecordOffset = v[3];
			_grabInvOffset = v[4];
		}
		else Console.WriteLine("[ITEM] layout mismatch for GrabItems (pick/view): the grab stays managed");
		return _grabLayoutOk;
	}

	/// The pickup queue's operation `k` (the host reads its effects and its record).
	internal static NativePickOp* GrabPickOp(int k) => (NativePickOp*)(_pick + _pickOpsOffset + k * _pickOpSize);

	/// Clears the view's dirty rows in the state (after a failure).
	private static void ClearGrabDirty(byte* state)
	{
		if (state == null || !_grabLayoutOk) return;
		ulong* dirty = (ulong*)(state + _grabInvOffset);
		dirty[0] = 0;
		dirty[1] = 0;
	}

	/// Plan 72 10b-8 fix 2 (part B): before a managed call of the grab, the world rows and the view's dirty rows (the inventory
	/// and bank4 rows a native pickup changed) are written back to the managed items, and the dirty set is cleared.
	internal static void FlushGrabView(byte* state)
	{
		FlushDirtyRows(state);
		if (!_grabLayoutOk || _grabPlayer == null) return;
		ulong* dirty = (ulong*)(state + _grabInvOffset);
		for (int r = 0; r < GrabViewRows; r++)
		{
			if ((dirty[r >> 6] & (1UL << (r & 63))) == 0) continue;
			if (r < GrabInventoryRows) ItemRecordBridge.Apply(_grabPlayer.inventory[r], ref _view[r]);
			else ItemRecordBridge.Apply(_grabPlayer.bank4.item[r - GrabInventoryRows], ref _view[r]);
		}
		dirty[0] = 0;
		dirty[1] = 0;
	}

	/// After a managed service changed row `r` of Main.item: the table row follows.

	/// After a managed service changed row `r` of Main.item: the table row follows.
	internal static void RepackRow(int r)
	{
		if (r >= 0 && r < TableRows) PackRow(Main.item[r], ref *(_table + r));
	}

	private static bool RunEntryBody(int entry, int slot, int arg)
	{
		bool owner = entry == EntryFindOwner;
		_journal.Clear();
		TickPack();
		PackRow(Main.item[slot], ref *_before);
		NativeNpcRng rng0 = NpcBridge.ReadRng();
		*_args = default;
		_args->Kind = (ushort)entry;
		_args->Ints[0] = slot;
		_args->Ints[1] = owner ? arg : Main.timeItemSlotCannotBeReusedFor[slot];
		*_rng = rng0;
		*_command = default;
		string why = null;
		int status;
		try
		{
			status = owner
				? trs_item_find_owner_start(_args, _input, _rng, _table, TableRows, _state, _command)
				: trs_item_update_start(_args, _input, _rng, _table, TableRows, _state, _command);
			int steps = 0;
			while (status == 0)
			{
				if (_command->Kind == NpcCommandKind.Done)
				{
					NpcBridge.WriteRng(ref *(NativeNpcRng*)(_state + StateRngOffset));
					FlushDirtyRows(_state);
					_journal.Clear();
					if (!owner) Main.timeItemSlotCannotBeReusedFor[slot] = *(int*)(_state + StateSlotLockOffset);
					return true;
				}
				if (++steps > MaxSteps) { why = "too many steps"; break; }
				NpcBridge.WriteRng(ref *(NativeNpcRng*)(_state + StateRngOffset));
				*_host = default;
				if (!ItemCalls.Execute(slot, _command, _host, _state, out why)) break;
				_host->Rng = NpcBridge.ReadRng();
				status = trs_item_update_resume(_state, _host, _input, _table, TableRows, _state, _command);
			}
			why ??= "status " + status + " at command " + _command->Kind;
		}
		catch (Exception e)
		{
			why = e.GetType().Name + ": " + e.Message;
		}
		// Failure: the item's row and Main.rand go back to the copies taken at the start; the table is repacked next time.
		// (Main.item[slot] is still the pre-run item here: the native run writes managed only at DONE.)
		string state = Describe(Main.item[slot]);
		for (int k = _journal.Count - 1; k >= 0; k--)
		{
			NativeItemWorld row = _journal[k].Value;
			ApplyRow(_journal[k].Key, &row);
		}
		_journal.Clear();
		ApplyRow(slot, _before);
		NpcBridge.WriteRng(ref rng0);
		_tick = -1;
		_failures++;
		Console.WriteLine("[ITEM] native entry " + entry + " failed (slot " + slot + "): " + why + " (failures=" + _failures + ") " + state);
		return false;
	}
}
