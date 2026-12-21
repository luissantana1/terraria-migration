using System;
using System.Collections.Generic;
using Terraria.GameContent;
using Terraria.GameContent.Events;
using Terraria.ID;

namespace Terraria.PortDiag;

// Platform step 1c (plans/63): SIM_SNAPSHOT_SWEEP=1 reads every published snapshot back from the native interface and
// compares each row with the managed object it describes, field by field, and the row count with the active entities.
// Read-only. Report at exit: `[SIM] snapshot sweep: ...`.
internal static unsafe class SimSnapshotSweep
{
	private static int _state;
	private static SimHost.NativeEntitySnap[] _buf = new SimHost.NativeEntitySnap[2048];
	private static long _ticks, _rows, _mismatches, _trailRows, _trailPoints, _projTrailRows, _playerRows, _lightRows;
	private static SimHost.NativePlayerSnap[] _playerBuf = new SimHost.NativePlayerSnap[256];
	private static SimHost.NativeTrailRow[] _trailBuf = new SimHost.NativeTrailRow[256];
	private static SimHost.NativeTrailPoint[] _pointBuf = new SimHost.NativeTrailPoint[1024];
	private static readonly List<string> _first = new List<string>();

	internal static bool On
	{
		get
		{
			if (_state == 0) _state = Environment.GetEnvironmentVariable("SIM_SNAPSHOT_SWEEP") == "1" ? 1 : -1;
			return _state == 1;
		}
	}

	internal static void Check()
	{
		SimHost.NativeWorldSnap world;
		int count;
		int status;
		fixed (SimHost.NativeEntitySnap* p = _buf) status = SimHost.trs_sim_snapshot_read(&world, p, _buf.Length, out count);
		if (status == 2)
		{
			_buf = new SimHost.NativeEntitySnap[count * 2];
			fixed (SimHost.NativeEntitySnap* p = _buf) status = SimHost.trs_sim_snapshot_read(&world, p, _buf.Length, out count);
		}
		_ticks++;
		if (status != 0) { Miss("read status " + status); return; }
		if (world.Tick != SimHost.Tick || world.Time != Main.time || (world.DayTime != 0) != Main.dayTime || world.MoonPhase != Main.moonPhase) Miss("world at tick " + SimHost.Tick);
		// Version 5: the visual clocks, bit for bit (the managed values after the tick's update).
		if (BitConverter.DoubleToInt64Bits(world.TimeForVisualEffects) != BitConverter.DoubleToInt64Bits(Main.timeForVisualEffects) || BitConverter.SingleToInt32Bits(world.GlobalTimeWrappedHourly) != BitConverter.SingleToInt32Bits(Main.GlobalTimeWrappedHourly)) Miss("visual clocks at tick " + SimHost.Tick);
		// Version 32: Main.mouseTextColor after the tick's update.
		if (world.MouseTextColor != Main.mouseTextColor) Miss("mouseTextColor at tick " + SimHost.Tick);
		// Version 39: the smart cursor outputs and the locked direction, as the managed values are after the tick's update.
		{
			SimHost.SmartCursorDirectionOf(out byte dirSet, out sbyte dirX, out sbyte dirY);
			if (world.SmartCursorShowing != (Main.SmartCursorShowing ? 1 : 0) || world.SmartCursorX != Main.SmartCursorX || world.SmartCursorY != Main.SmartCursorY
				|| world.LockedDirectionSet != dirSet || world.LockedDirectionX != dirX || world.LockedDirectionY != dirY) Miss("smart cursor at tick " + SimHost.Tick);
			// Version 41: Main.vampireSeed (a world flag), against the managed static.
			if (world.VampireSeed != (Main.vampireSeed ? 1 : 0)) Miss("vampire seed at tick " + SimHost.Tick);
			// Version 42: Main.worldSurface and Main.rockLayer, bit for bit.
			if (BitConverter.DoubleToInt64Bits(world.WorldSurface) != BitConverter.DoubleToInt64Bits(Main.worldSurface) || BitConverter.DoubleToInt64Bits(world.RockLayer) != BitConverter.DoubleToInt64Bits(Main.rockLayer)) Miss("world surface or rock layer at tick " + SimHost.Tick);
		}
		// Version 43 (plan 70 8c2c): the weather, the storm, the ore finder's scan and the master-mode bit, against the managed statics.
		{
			var sc = Main.PlayerSceneMetrics;
			if (BitConverter.SingleToInt32Bits(world.MaxRaining) != BitConverter.SingleToInt32Bits(Main.maxRaining) || world.NumClouds != Main.numClouds
				|| world.Sandstorm != (Sandstorm.Happening ? 1 : 0) || world.Storm != (Main.IsItStorming ? 1 : 0)
				|| world.BestOreType != sc.BestOreType || world.BestOreX != sc.BestOrePosition.X || world.BestOreY != sc.BestOrePosition.Y
				|| ((world.EventFlags >> 37) & 1) != (Main.masterMode ? 1UL : 0UL)) Miss("version 43 world fields at tick " + SimHost.Tick);
		}
		// Version 7: the event flags and the cloud values (bit for bit).
		if (world.EventFlags != SimHost.EventFlags() || BitConverter.SingleToInt32Bits(world.CloudBGActive) != BitConverter.SingleToInt32Bits(Main.cloudBGActive) || BitConverter.SingleToInt32Bits(world.CloudAlpha) != BitConverter.SingleToInt32Bits(Main.cloudAlpha)) Miss("event flags or clouds at tick " + SimHost.Tick);
		// Version 12: the day rate (Main.dayRate).
		if (world.DayRate != Main.dayRate) Miss("day rate at tick " + SimHost.Tick);
		int expected = 0;
		for (int i = 0; i < 255; i++) if (Main.player[i].active) expected++;
		for (int i = 0; i < Main.maxNPCs; i++) if (Main.npc[i].active) expected++;
		for (int i = 0; i < Main.maxProjectiles; i++) if (Main.projectile[i].active) expected++;
		for (int i = 0; i < 400; i++) if (Main.item[i].active) expected++;
		if (count != expected) Miss("rows " + count + " active " + expected + " at tick " + SimHost.Tick);
		for (int k = 0; k < count; k++)
		{
			_rows++;
			SimHost.NativeEntitySnap got = _buf[k];
			SimHost.NativeEntitySnap want = got.Kind switch
			{
				SimHost.SnapPlayer => SimHost.PlayerRow(got.Index),
				SimHost.SnapNpc => SimHost.NpcRow(got.Index),
				SimHost.SnapProjectile => SimHost.ProjectileRow(got.Index),
				_ => SimHost.ItemRow(got.Index),
			};
			if (!Same(got, want)) Miss("kind " + got.Kind + " slot " + got.Index + " at tick " + SimHost.Tick);
			// Version 40: the NPC health bar and name fields, against the managed NPC itself (not through the packer).
			if (got.Kind == SimHost.SnapNpc) { CheckV40Npc(got); CheckV43Npc(got); }
		}
		CheckTrails();
		CheckPlayers();
		CheckLights();
		CheckItems();
		CheckContainer();
		CheckStations();
		CheckUi();
		CheckPulse();
		CheckClientFx();
	}

	// Version 50 (plan 70 8d2f, decision 52): the blocked-slot pulse, read back and compared with the managed table after this tick: the
	// flag, and the PulseSlots bytes while a pulse is active. The managed bytes are packed without the SNAP_PULSE_NEG switch.
	private static readonly byte[] _pulseWant = new byte[SimHost.PulseSlots];
	private static readonly byte[] _pulseGot = new byte[SimHost.PulseSlots];
	private static long _pulseTicks, _pulseSlotsActive, _pulseBytesCompared;

	private static void CheckPulse()
	{
		int want = SimHost.PackPulseManaged(_pulseWant);
		int status = SimHost.ReadPulse(_pulseGot, out byte present);
		if (status != 0) { Miss("pulse read status " + status + " at tick " + SimHost.Tick); return; }
		if (want > 0) { _pulseTicks++; _pulseSlotsActive += want; }
		if ((present != 0) != (want > 0)) { Miss("pulse flag " + present + " expected " + (want > 0 ? 1 : 0) + " (active bytes " + want + ") at tick " + SimHost.Tick); return; }
		if (want == 0) return;
		for (int k = 0; k < SimHost.PulseSlots; k++)
		{
			_pulseBytesCompared++;
			if (_pulseGot[k] != _pulseWant[k]) Miss("pulse byte " + k + " got " + _pulseGot[k] + " want " + _pulseWant[k] + " at tick " + SimHost.Tick);
		}
	}

	// Version 51 (plan 70 8d3d, decision 56; kinds 24 and 25 since 8d5e, decision 69): the client-effect section, read back after this tick and compared with the host's own list
	// of the client kinds drained for this tick (SimEffects.TickClientFx): the row count, the dropped count and every row field for field
	// (floats bit for bit). Non-vacuity: the ticks with rows and the rows compared. SNAP_CFX_NEG=1 packs no section (the negative: every
	// tick with rows must mismatch).
	private static readonly SimHost.NativeEffect[] _cfxGot = new SimHost.NativeEffect[SimHost.ClientFxMax];
	// Version 51 (decision 57): the reference is the host's drained list, which only exists while the sim defers its effects (SIM_EFFECTS=1).
	// With SIM_EFFECTS off the section still gets the coin-state rows but the host drains none, so the comparison is skipped there and
	// counted as "client-effect skipped ticks" in the summary.
	private static long _cfxTicks, _cfxRowsCompared, _cfxSkippedTicks;

	private static unsafe void CheckClientFx()
	{
		if (!SimHost.EffectsDeferred) { _cfxSkippedTicks++; return; }
		var want = SimEffects.TickClientFx;
		int keep = Math.Min(want.Count, SimHost.ClientFxMax);
		int wantDropped = want.Count - keep;
		int status = SimHost.ReadClientFx(_cfxGot, out int n, out ushort dropped);
		if (status != 0) { Miss("client-effect read status " + status + " at tick " + SimHost.Tick); return; }
		if (keep > 0) _cfxTicks++;
		if (n != keep || dropped != wantDropped) { Miss("client-effect count " + n + " dropped " + dropped + ", expected " + keep + " and " + wantDropped + " at tick " + SimHost.Tick); return; }
		for (int k = 0; k < keep; k++)
		{
			_cfxRowsCompared++;
			if (!SameEffect(_cfxGot[k], want[k])) Miss("client-effect row " + k + " at tick " + SimHost.Tick);
		}
	}

	private static unsafe bool SameEffect(SimHost.NativeEffect a, SimHost.NativeEffect b)
	{
		if (a.Tick != b.Tick || a.Source != b.Source || a.Entity != b.Entity || a.Kind != b.Kind) return false;
		for (int k = 0; k < 8; k++) if (a.Ints[k] != b.Ints[k]) return false;
		for (int k = 0; k < 16; k++) if (BitConverter.SingleToInt32Bits(a.Floats[k]) != BitConverter.SingleToInt32Bits(b.Floats[k])) return false;
		return true;
	}

	// Version 49 (plan 70 8d2e part C, decision 40), header version 52 (plan 70 8d5b, decision 65): the open container of the item owner,
	// read back and compared with the managed state after this tick: the header (row count, owner, kind, bank, npcShop), every row byte
	// for byte, and the 62 scalars for a chest or a bank with rows. The managed kind is written here from Player.chest and Main.npcShop
	// (independent of the native rule): a chest, a bank, the shop when no chest is open and npcShop > 0, else none. Non-vacuity: the
	// kinds and the non-empty rows are counted.
	private static readonly SimHost.NativeItemRow[] _contBuf = new SimHost.NativeItemRow[SimHost.ContainerRows];
	private static readonly SimHost.NativeItemRow[] _contWant = new SimHost.NativeItemRow[SimHost.ContainerRows];
	private static readonly byte[] _contColours = new byte[SimHost.ContainerRows * 4];
	// Version 53 (plan 70 8d5d, decision 68): SNAP_COINS_NEG=1 adds 1 copper-equivalent to every managed bank total (the negative: every tick must mismatch).
	internal static readonly bool CoinsNeg = PortDiagEnv.Get("SNAP_COINS_NEG") == "1";
	private static long _contTables, _contClosed, _contOpenChest, _contOpenBank, _contOpenShop, _contRowsChecked, _contChestNonEmpty, _contBankNonEmpty, _contShopNonEmpty, _contScalarsChecked, _contNpcShopTicks;
	private static long _contCoinsChecked, _contCoinTicks, _contCustomChecked, _contCustomTicks, _contCustomRows;

	private static unsafe void CheckContainer()
	{
		SimHost.NativeContainerHeader hd;
		SimHost.NativeContainerScalars got;
		byte hasGot;
		SimHost.NativeShopCustom gotCustom;
		byte hasCustom;
		int status = SimHost.ReadContainer(_contBuf, out hd, out got, out hasGot, out gotCustom, out hasCustom);
		if (status != 0) { Miss("container read status " + status); return; }
		_contTables++;
		int slot = SimHost.ItemOwnerSlot();
		byte wantOwner = slot < 0 ? SimHost.ItemOwnerNone : (byte)slot;
		Player p = slot < 0 ? null : Main.player[slot];
		int chest = p == null ? -1 : p.chest;
		int npcShop = Main.npcShop;
		if (npcShop > 0) _contNpcShopTicks++;
		byte wantKind = SimHost.ContainerKindNone, wantBank = 0;
		if (chest == -1) wantKind = npcShop > 0 ? SimHost.ContainerKindShop : SimHost.ContainerKindNone;
		else if (chest >= 0) wantKind = SimHost.ContainerKindChest;
		else { wantKind = SimHost.ContainerKindBank; wantBank = (byte)(-2 - chest); }
		int want;
		Chest c = null;
		if (wantKind == SimHost.ContainerKindShop)
		{
			want = SimHost.PackShopRows(_contWant);
			_contOpenShop++;
		}
		else
		{
			c = SimHost.ContainerObjectOf(p, chest);
			want = SimHost.PackContainerRows(c, _contWant);
			SimHost.ColoursOf(_contWant, want, _contColours);
			if (wantKind == SimHost.ContainerKindNone) _contClosed++;
			else if (wantKind == SimHost.ContainerKindChest) _contOpenChest++;
			else _contOpenBank++;
		}
		bool scalarsWanted = want > 0 && (wantKind == SimHost.ContainerKindChest || wantKind == SimHost.ContainerKindBank);
		if (hd.Rows != want || hd.Owner != wantOwner || hd.Kind != wantKind || hd.Bank != wantBank || hd.NpcShop != npcShop || hasGot != (scalarsWanted ? 1 : 0))
		{
			Miss("container header rows " + hd.Rows + " expected " + want + " owner " + hd.Owner + " expected " + wantOwner + " kind " + hd.Kind + " expected " + wantKind + " bank " + hd.Bank + " expected " + wantBank + " npcShop " + hd.NpcShop + " expected " + npcShop + " at tick " + SimHost.Tick);
			return;
		}
		for (int k = 0; k < hd.Rows; k++)
		{
			_contRowsChecked++;
			SimHost.NativeItemRow a = _contBuf[k], b = _contWant[k];
			if (a.Rec.type != 0)
			{
				if (wantKind == SimHost.ContainerKindShop) _contShopNonEmpty++;
				else if (wantKind == SimHost.ContainerKindChest) _contChestNonEmpty++;
				else _contBankNonEmpty++;
			}
			byte* pa = (byte*)&a, pb = (byte*)&b;
			for (int i = 0; i < sizeof(SimHost.NativeItemRow); i++) if (pa[i] != pb[i]) { Miss("container row " + k + " byte " + i + " kind " + wantKind + " at tick " + SimHost.Tick); break; }
		}
		// Version 53 (decision 68): the four bank totals (Utils.CoinsCount over each managed bank, as DrawSavings reads them; zeros with
		// nothing open or no owner) and the shop's custom prices (the managed shop rows packed this tick), read back and compared.
		long[] wantCoins = new long[4];
		if (p != null && wantKind != SimHost.ContainerKindNone)
		{
			Chest[] banks = { p.bank, p.bank2, p.bank3, p.bank4 };
			for (int b = 0; b < 4; b++) if (banks[b] != null) wantCoins[b] = Utils.CoinsCount(out var _, banks[b].item);
		}
		long[] gotCoins = { hd.BankCoin0, hd.BankCoin1, hd.BankCoin2, hd.BankCoin3 };
		bool anyCoins = false;
		for (int b = 0; b < 4; b++)
		{
			long w = wantCoins[b] + (CoinsNeg ? 1 : 0);
			_contCoinsChecked++;
			if (wantCoins[b] != 0) anyCoins = true;
			if (gotCoins[b] != w) Miss("container bank coins " + b + " " + gotCoins[b] + " expected " + w + " at tick " + SimHost.Tick);
		}
		if (anyCoins) _contCoinTicks++;
		bool wantCustom = wantKind == SimHost.ContainerKindShop && want > 0;
		if ((hasCustom != 0) != wantCustom) Miss("container custom prices present " + hasCustom + " expected " + (wantCustom ? 1 : 0) + " at tick " + SimHost.Tick);
		else if (wantCustom)
		{
			_contCustomChecked++;
			if (SimHost.ShopCustomMask != 0) _contCustomTicks++;
			if (gotCustom.Mask != SimHost.ShopCustomMask) Miss("container custom price mask " + gotCustom.Mask + " expected " + SimHost.ShopCustomMask + " at tick " + SimHost.Tick);
			for (int k = 0; k < SimHost.ContainerRows; k++)
			{
				if (((SimHost.ShopCustomMask >> k) & 1) != 0) _contCustomRows++;
				if (gotCustom.Prices[k] != SimHost.ShopCustomPrices[k]) { Miss("container custom price row " + k + " " + gotCustom.Prices[k] + " expected " + SimHost.ShopCustomPrices[k] + " at tick " + SimHost.Tick); break; }
			}
		}
		if (scalarsWanted)
		{
			_contScalarsChecked++;
			SimHost.NativeContainerScalars sc = SimHost.ContainerScalarsOf(p, c);
			byte* pa = (byte*)&got, pb = (byte*)&sc;
			for (int i = 0; i < sizeof(SimHost.NativeContainerScalars); i++) if (pa[i] != pb[i]) { Miss("container scalars byte " + i + " at tick " + SimHost.Tick); break; }
		}
	}

	// Version 44 (plan 70 8d1 part 0, decision 27): the owner's item table, read back and compared row by row and byte for byte with
	// the managed items packed at this tick (SimHost.PackItemTable, the same packer the publish used). The count of non-empty rows is
	// reported, so a run whose owner holds nothing cannot pass as a check.
	private static readonly SimHost.NativeItemRow[] _itemBuf = new SimHost.NativeItemRow[SimHost.ItemTableRows];
	private static readonly SimHost.NativeItemRow[] _itemWant = new SimHost.NativeItemRow[SimHost.ItemTableRows];
	private static long _itemTables, _itemRowsChecked, _itemRowsNonEmpty, _hotbarCountsShown;

	private static unsafe void CheckItems()
	{
		int count, status;
		byte owner;
		fixed (SimHost.NativeItemRow* p = _itemBuf) status = SimHost.trs_sim_snapshot_read_items(p, _itemBuf.Length, out count, out owner);
		if (status != 0) { Miss("item read status " + status); return; }
		_itemTables++;
		SimHost.PackItemTable(_itemWant, out byte wantOwner);
		if (count != SimHost.ItemTableRows || owner != wantOwner) { Miss("item table rows " + count + " owner " + owner + " expected " + wantOwner + " at tick " + SimHost.Tick); return; }
		for (int k = 0; k < count; k++)
		{
			_itemRowsChecked++;
			SimHost.NativeItemRow a = _itemBuf[k], b = _itemWant[k];
			if (a.Rec.type != 0) _itemRowsNonEmpty++;
			byte* pa = (byte*)&a, pb = (byte*)&b;
			for (int i = 0; i < sizeof(SimHost.NativeItemRow); i++) if (pa[i] != pb[i]) { Miss("item row " + k + " byte " + i + " at tick " + SimHost.Tick); break; }
		}
	}

	// Version 45 (plan 70 8d1a3, decision 29): Player.channel against the managed player after the tick.
	private static unsafe void CheckV45Player(SimHost.NativePlayerSnap g, int slot)
	{
		Player p = Main.player[slot];
		if (g.Channel != (p.channel ? 1 : 0)) Miss("player version 45 channel slot " + slot + " at tick " + SimHost.Tick);
	}

	// Version 46 (plan 70 8d1b2, decision 31): Player.hideMisc bits 0-4 against the managed player after the tick.
	private static unsafe void CheckV46Player(SimHost.NativePlayerSnap g, int slot)
	{
		Player p = Main.player[slot];
		int want = 0;
		for (int k = 0; k < 5; k++) if (p.hideMisc[k]) want |= 1 << k;
		if (g.HideMisc != want) Miss("player version 46 hideMisc slot " + slot + " at tick " + SimHost.Tick);
	}

	// Version 47 (plan 70 8d1c, decision 32): Player.unlockedSuperCart (bit 0) and Player.enabledSuperCart (bit 1) against the managed player after the tick.
	private static unsafe void CheckV47Player(SimHost.NativePlayerSnap g, int slot)
	{
		Player p = Main.player[slot];
		int want = (p.unlockedSuperCart ? 1 : 0) | (p.enabledSuperCart ? 2 : 0);
		if (g.SuperCart != want) Miss("player version 47 superCart slot " + slot + " at tick " + SimHost.Tick);
	}

	// Version 44: a player's hotbar, potion, loadout and hide scalars and owned counts against the managed player after the tick; the
	// owner-only fields (AnyoneToSpectate, the hotbar counts) against the managed owner, and zero for the other players.
	private static unsafe void CheckV44Player(SimHost.NativePlayerSnap g, int slot)
	{
		Player p = Main.player[slot];
		bool ok = g.SelectedHotbar == p.selectedItemState.Hotbar && g.SelectedOverridden == (p.selectedItemState.HasActiveOverride ? 1 : 0)
			&& g.PotionDelay == p.potionDelay && g.PotionDelayTime == p.potionDelayTime && g.ManaPotionDelay == p.manaPotionDelay
			&& g.CurrentLoadoutIndex == p.CurrentLoadoutIndex
			&& g.OwnedCounts[2] == (short)p.ownedProjectileCounts[1098] && g.OwnedCounts[3] == (short)p.ownedProjectileCounts[1123];
		for (int k = 0; ok && k < 10; k++) ok = g.HideVisibleAccessory[k] == (p.hideVisibleAccessory[k] ? 1 : 0);
		bool owner = SimHost.ItemOwnerSlot() == slot;
		ok = ok && g.AnyToSpectate == (owner && p.AnyoneToSpectate() ? 1 : 0);
		for (int k = 0; ok && k < 10; k++)
		{
			int want = owner ? SimHost.HotbarCountOf(p, p.inventory, k) : 0;
			ok = g.HotbarCount[k] == want;
			if (want >= 0 && owner) _hotbarCountsShown++;
		}
		if (!ok) Miss("player version 44 fields slot " + slot + " at tick " + SimHost.Tick);
	}

	private static LightRecorder.Row[] _lightBuf = new LightRecorder.Row[1024];

	// Version 36: the light list. The native copy of the tick's lights must equal the managed recorder's, row for row, bit for bit.
	private static void CheckLights()
	{
		int count, status;
		fixed (LightRecorder.Row* p = _lightBuf) status = LightRecorder.trs_sim_snapshot_read_lights(p, _lightBuf.Length, out count);
		if (status == 2)
		{
			_lightBuf = new LightRecorder.Row[count * 2];
			fixed (LightRecorder.Row* p = _lightBuf) status = LightRecorder.trs_sim_snapshot_read_lights(p, _lightBuf.Length, out count);
		}
		if (status != 0) { Miss("light read status " + status); return; }
		var want = LightRecorder.TickLights;
		if (count != want.Count) { Miss("lights " + count + " recorded " + want.Count + " at tick " + SimHost.Tick); return; }
		for (int k = 0; k < count; k++)
		{
			_lightRows++;
			LightRecorder.Row a = _lightBuf[k], b = want[k];
			byte* pa = (byte*)&a, pb = (byte*)&b;
			for (int i = 0; i < sizeof(LightRecorder.Row); i++) if (pa[i] != pb[i]) { Miss("light " + k + " byte " + i + " at tick " + SimHost.Tick); break; }
		}
	}

	// Version 10: the player side table. One row per active player, in slot order, each compared with the managed player.
	private static void CheckPlayers()
	{
		int count, status;
		fixed (SimHost.NativePlayerSnap* p = _playerBuf) status = SimHost.trs_sim_snapshot_read_players(p, _playerBuf.Length, out count);
		if (status != 0) { Miss("player read status " + status); return; }
		int at = 0;
		for (int i = 0; i < 255; i++)
		{
			if (!Main.player[i].active) continue;
			_playerRows++;
			if (at >= count) { Miss("player row missing: slot " + i + " at tick " + SimHost.Tick); break; }
			SimHost.NativePlayerSnap got = _playerBuf[at++], want = SimHost.PlayerSnapOf(i);
			byte* pa = (byte*)&got, pb = (byte*)&want;
			for (int b = 0; b < sizeof(SimHost.NativePlayerSnap); b++) if (pa[b] != pb[b]) { Miss("player slot " + i + " byte " + b + " at tick " + SimHost.Tick); break; }
			CheckV40Player(got, i);
			CheckV41Player(got, i);
			CheckV42Player(got, i);
			CheckV43Player(got, i);
			CheckV44Player(got, i);
			CheckV45Player(got, i);
			CheckV46Player(got, i);
			CheckV47Player(got, i);
		}
		if (at != count) Miss("player rows " + count + " expected " + at + " at tick " + SimHost.Tick);
	}

	// Version 4: the trail side table. Every NPC of a NpcTrailReaders.Types type has one row, in slot order, with its points
	// (oldPos, oldRot) in the pool; each row and each point is compared with the managed NPC.
	private static void CheckTrails()
	{
		int rowCount, pointCount;
		int status;
		fixed (SimHost.NativeTrailRow* pr = _trailBuf) fixed (SimHost.NativeTrailPoint* pp = _pointBuf)
			status = SimHost.trs_sim_snapshot_read_trails(pr, _trailBuf.Length, pp, _pointBuf.Length, out rowCount, out pointCount);
		if (status == 2)
		{
			_trailBuf = new SimHost.NativeTrailRow[rowCount * 2 + 1];
			_pointBuf = new SimHost.NativeTrailPoint[pointCount * 2 + 1];
			fixed (SimHost.NativeTrailRow* pr = _trailBuf) fixed (SimHost.NativeTrailPoint* pp = _pointBuf)
				status = SimHost.trs_sim_snapshot_read_trails(pr, _trailBuf.Length, pp, _pointBuf.Length, out rowCount, out pointCount);
		}
		if (status != 0) { Miss("trail read status " + status); return; }
		int expectedRows = 0, expectedPoints = 0, at = 0, pool = 0;
		bool stop = false;
		foreach (byte kind in SimHost.TrailKinds)
		{
			for (int i = 0; i < SimHost.TrailSlots(kind) && !stop; i++)
			{
				if (!SimHost.TrailRowOf(kind, i, out SimHost.NativeTrailRow want)) continue;
				expectedRows++;
				expectedPoints += want.Len;
				_trailRows++;
				if (kind == SimHost.SnapProjectile) _projTrailRows++;
				if (at >= rowCount) { Miss("trail row missing: kind " + kind + " slot " + i + " at tick " + SimHost.Tick); stop = true; break; }
				SimHost.NativeTrailRow got = _trailBuf[at];
				if (got.Kind != want.Kind || got.Index != want.Index || got.Type != want.Type || got.Len != want.Len) Miss("trail row kind " + kind + " slot " + i + " at tick " + SimHost.Tick);
				for (int k = 0; k < want.Len; k++)
				{
					_trailPoints++;
					int p = pool + k;
					if (p >= pointCount || !SamePoint(_pointBuf[p], SimHost.TrailPointOf(kind, i, k))) { Miss("trail point kind " + kind + " slot " + i + " k " + k + " at tick " + SimHost.Tick); break; }
				}
				pool += want.Len;
				at++;
			}
		}
		if (rowCount != expectedRows || pointCount != expectedPoints) Miss("trail rows " + rowCount + " expected " + expectedRows + ", points " + pointCount + " expected " + expectedPoints + " at tick " + SimHost.Tick);
	}

	private static bool SamePoint(SimHost.NativeTrailPoint a, SimHost.NativeTrailPoint b)
	{
		byte* pa = (byte*)&a, pb = (byte*)&b;
		for (int i = 0; i < sizeof(SimHost.NativeTrailPoint); i++) if (pa[i] != pb[i]) return false;
		return true;
	}

	// Version 41 (plan 70 8c2a): a player's resource bar inputs (statLifeMax, ghost, the 44 buff slots, breath, lava, honeyWet,
	// mount.BuffType when active else -1), against the managed player after the tick (not through the packer).
	private static unsafe void CheckV41Player(SimHost.NativePlayerSnap g, int slot)
	{
		Player p = Main.player[slot];
		bool ok = g.StatLifeMaxBase == p.statLifeMax && g.Ghost == (p.ghost ? 1 : 0) && g.Breath == p.breath && g.BreathMax == p.breathMax
			&& g.LavaTime == p.lavaTime && g.LavaMax == p.lavaMax && g.LavaWet == (p.lavaWet ? 1 : 0) && g.HoneyWet == (p.honeyWet ? 1 : 0)
			&& g.MountBuff == (p.mount.Active ? p.mount.BuffType : -1);
		for (int k = 0; ok && k < Player.maxBuffs; k++) ok = g.BuffType[k] == p.buffType[k] && g.BuffTime[k] == p.buffTime[k];
		if (!ok) Miss("player version 41 fields slot " + slot + " at tick " + SimHost.Tick);
	}

	// Version 42 (plan 70 8c2b part 2): the hotbar, info accessory and builder toggle inputs, against the managed player after the
	// tick (not through the packer). CanDeathSpectate is re-evaluated from dead, ghost and deadTime (the vanilla rule, Player.cs 4079).
	private static unsafe void CheckV42Player(SimHost.NativePlayerSnap g, int slot)
	{
		Player p = Main.player[slot];
		bool canSpectate = p.dead && !p.ghost && p.deadTime >= Player.DeadSpectatingLockoutTime;
		bool ok = g.SelectedItem == p.selectedItem && g.HbLocked == (p.hbLocked ? 1 : 0)
			&& g.AccWatch == p.accWatch && BitConverter.DoubleToInt64Bits(g.AccWatchTime) == BitConverter.DoubleToInt64Bits(p.accWatchTime)
			&& g.AccDepthMeter == p.accDepthMeter && g.AccCompass == p.accCompass
			&& g.AccCalendar == (p.accCalendar ? 1 : 0) && g.AccWeatherRadio == (p.accWeatherRadio ? 1 : 0) && g.AccStopwatch == (p.accStopwatch ? 1 : 0)
			&& g.AccOreFinder == (p.accOreFinder ? 1 : 0) && g.AccFishFinder == (p.accFishFinder ? 1 : 0) && g.AccJarOfSouls == (p.accJarOfSouls ? 1 : 0)
			&& g.AccDreamCatcher == (p.accDreamCatcher ? 1 : 0) && g.AccCritterGuide == (p.accCritterGuide ? 1 : 0)
			&& g.AccCritterGuideNumber == p.accCritterGuideNumber && g.AccCritterGuideCounter == p.accCritterGuideCounter
			&& g.AccThirdEye == (p.accThirdEye ? 1 : 0) && g.AccThirdEyeNumber == p.accThirdEyeNumber && g.AccThirdEyeCounter == p.accThirdEyeCounter
			&& g.Spectating == p.spectating && g.CanDeathSpectate == (canSpectate ? 1 : 0) && g.Sign == p.sign && g.Chest == p.chest;
		for (int k = 0; ok && k < 13; k++) ok = g.HideInfo[k] == (p.hideInfo[k] ? 1 : 0);
		for (int k = 0; ok && k < 12; k++) ok = g.BuilderAccStatus[k] == p.builderAccStatus[k];
		if (!ok) Miss("player version 42 fields slot " + slot + " at tick " + SimHost.Tick);
	}

	// Version 43 (plan 70 8c2c): a player's lastCreatureHit, its kill count, the fishing conditions, the wire and builder bools and
	// extraAccessory, against the managed player (the fishing conditions through GetFishingConditions()).
	private static unsafe void CheckV43Player(SimHost.NativePlayerSnap g, int slot)
	{
		Player p = Main.player[slot];
		var fishing = p.GetFishingConditions();
		bool ok = g.LastCreatureHit == p.lastCreatureHit
			&& g.LastCreatureKillCount == (p.lastCreatureHit > 0 ? BannerSystem.GetKillCount(p.lastCreatureHit) : 0)
			&& g.FishBaitType == fishing.BaitItemType && g.FishFinalLevel == fishing.FinalFishingLevel
			&& g.InfoAccMechShowWires == (p.InfoAccMechShowWires ? 1 : 0) && g.AutoPaint == (p.autoPaint ? 1 : 0)
			&& g.AutoActuator == (p.autoActuator ? 1 : 0) && g.UnlockedBiomeTorches == (p.unlockedBiomeTorches ? 1 : 0)
			&& g.ExtraAccessory == (p.extraAccessory ? 1 : 0);
		if (!ok) Miss("player version 43 fields slot " + slot + " at tick " + SimHost.Tick);
	}

	// Version 43 (plan 70 8c2c): an NPC's rarity, damage, friendly and dontCountMe, against the managed NPC.
	private static unsafe void CheckV43Npc(SimHost.NativeEntitySnap g)
	{
		NPC n = Main.npc[g.Index];
		byte flags = (byte)((n.friendly ? 1 : 0) | (n.dontCountMe ? 2 : 0));
		if (g.Rarity != n.rarity || g.NpcDamage != n.damage || g.NpcFlags != flags) Miss("npc version 43 fields slot " + g.Index + " at tick " + SimHost.Tick);
	}

	// Version 40 (plan 70 8c1 part 4): an NPC's ShowLife, nameOver, netOffset, realLife, shimmerTransparency, homeless,
	// nextDialogue.ShowIndicator and GivenName, as the managed NPC has them after the tick.
	private static unsafe void CheckV40Npc(SimHost.NativeEntitySnap g)
	{
		NPC n = Main.npc[g.Index];
		bool ok = g.ShowLife == (n.ShowLife ? 1 : 0) && g.NameOver == n.nameOver && g.NetOffsetX == n.netOffset.X && g.NetOffsetY == n.netOffset.Y
			&& g.RealLife == n.realLife && g.ShimmerTransparency == n.shimmerTransparency && g.Homeless == (n.homeless ? 1 : 0)
			&& g.ShowIndicator == (n.nextDialogue != null && n.nextDialogue.ShowIndicator ? 1 : 0) && g.GivenNameLen == n.GivenName.Length;
		for (int k = 0; ok && k < n.GivenName.Length; k++) ok = g.GivenName[k] == n.GivenName[k];
		if (!ok) Miss("npc version 40 fields slot " + g.Index + " at tick " + SimHost.Tick);
	}

	// Version 40: a player's team and name (UTF-16 units, Player.nameLen 20) against the managed player.
	private static unsafe void CheckV40Player(SimHost.NativePlayerSnap g, int slot)
	{
		Player p = Main.player[slot];
		bool ok = g.Team == p.team && g.NameLen == p.name.Length;
		for (int k = 0; ok && k < 20; k++) ok = g.Name[k] == (k < p.name.Length ? p.name[k] : (char)0);
		if (!ok) Miss("player version 40 fields slot " + slot + " at tick " + SimHost.Tick);
	}

	private static bool Same(SimHost.NativeEntitySnap a, SimHost.NativeEntitySnap b)
	{
		byte* pa = (byte*)&a, pb = (byte*)&b;
		for (int i = 0; i < sizeof(SimHost.NativeEntitySnap); i++) if (pa[i] != pb[i]) return false;
		return true;
	}

	// Version 54 (plan 70 8d6e, decision 74): the crafting stations, read back and compared with the managed owner's adjTile and adjacency
	// flags after this tick (the station table comes from Rust: trs_sim_station_tiles). SNAP_STATIONS_NEG=1 inverts the managed side:
	// every tick must then mismatch (the negative).
	internal static readonly bool StationsNeg = PortDiagEnv.Get("SNAP_STATIONS_NEG") == "1";
	private static long _stTicks, _stSet, _stBits;
	private static int[] _stTiles;

	private static unsafe void CheckStations()
	{
		if (_stTiles == null)
		{
			_stTiles = new int[SimHost.StationTileCount];
			int n;
			fixed (int* pt = _stTiles) n = SimHost.trs_sim_station_tiles(pt, _stTiles.Length);
			if (n != _stTiles.Length) { Miss("station tile table " + n); _stTiles = null; return; }
		}
		byte owner, flags;
		ulong tiles;
		int status = SimHost.trs_sim_snapshot_read_stations(out owner, out flags, out tiles);
		if (status != 0) { Miss("stations read status " + status); return; }
		_stTicks++;
		_stBits += _stTiles.Length;
		int slot = SimHost.ItemOwnerSlot();
		byte wantOwner = slot < 0 ? SimHost.ItemOwnerNone : (byte)slot;
		Player p = slot < 0 ? null : Main.player[slot];
		byte wantFlags = 0;
		ulong wantTiles = 0;
		if (p != null)
		{
			if (p.adjWaterSource) wantFlags |= SimHost.StationFlagWater;
			if (p.adjHoney) wantFlags |= SimHost.StationFlagHoney;
			if (p.adjLava) wantFlags |= SimHost.StationFlagLava;
			if (global::Terraria.GameContent.SpecialSeedFeatures.Mechdusa) wantFlags |= SimHost.StationFlagMechdusa;
			for (int k = 0; k < _stTiles.Length; k++)
			{
				int t = _stTiles[k];
				if (t < p.adjTile.Length && p.adjTile[t]) wantTiles |= 1UL << k;
			}
		}
		if (StationsNeg)
		{
			wantFlags = (byte)(~wantFlags & 0x0f);
			wantTiles = ~wantTiles & ((1UL << _stTiles.Length) - 1);
		}
		if (wantFlags != 0 || wantTiles != 0) _stSet++;
		if (owner != wantOwner || flags != wantFlags || tiles != wantTiles)
			Miss("stations owner " + owner + "/" + wantOwner + " flags " + flags + "/" + wantFlags + " tiles " + tiles + "/" + wantTiles + " at tick " + SimHost.Tick);
	}

	// Version 55 (plan 70 "8e1 follow-up B", decision 94): the UI section, read back and compared byte for byte with the managed truth
	// (SimHost.BuildUi, run again after the tick). SNAP_UI_NEG=1 inverts the managed local slot byte: every tick must then mismatch.
	internal static readonly bool UiNeg = PortDiagEnv.Get("SNAP_UI_NEG") == "1";
	private static long _uiTicks, _uiBytesCompared;

	// Version 56 (plan 70 "8e3 v56", decision 107): the chat tail (talkNPC, npcChatText, editSign, the open sign index) is in the same
	// byte compare. Version 57 (plan 70 "8e3 v57", decision 116): the record (the hovered sign index, the open sign's text, the hovered
	// sign's text, the edit text, each uncapped) too. The counters show how often each group is set; a mismatch names its group.
	private static long _uiTalkTicks, _uiChatTicks, _uiChatTruncTicks, _uiSignTicks, _uiEditTicks, _uiHoverTicks, _uiLongTicks;
	// Version 58 (plan 70 "8f v58", decision 118): the ticks with a pylon or a revenge marker, and the pylons and markers seen.
	private static long _uiPylonTicks, _uiPylonsSeen, _uiRevengeTicks, _uiRevengesSeen;
	// Version 58 (length-prefixed, decision 123): the active player and NPC rows seen in the lists, summed over the ticks.
	private static long _uiMapPlayerRowsSeen, _uiMapNpcRowsSeen;
	// Version 59 (plan 70 "8i v59"): the ticks with a non-default invasion progress (progress not -1), with the near flag set, and the
	// last report counter seen (the counter itself is compared byte for byte like the other fields).
	private static long _uiInvasionTicks, _uiInvasionNearTicks;
	private static uint _uiInvasionLastCount;
	// Version 60 (plan 72 10a.6): the ticks with a reforge item, a guide item, a world chest open (chest >= 0) and a bank open (chest -2..-5).
	private static long _uiReforgeTicks, _uiGuideTicks, _uiChestTicks, _uiBankTicks;

	// Version 58 (length-prefixed): reads the u32 count at `at` of a list whose entries are `entry` bytes, and moves `at` past the list.
	// Past the end of the bytes the count is 0 and `at` stops at the end.
	private static long ListCount(byte[] want, ref long at, int entry)
	{
		if (at + 4 > want.Length) { at = want.Length; return 0; }
		long n = BitConverter.ToUInt32(want, (int)at);
		at += 4 + n * entry;
		return n;
	}

	private static string UiGroupName(int i)
	{
		if (i < SimHost.UiBaseSize) return "v55 section";
		if (i < SimHost.UiNpcChatAt) return "talk_npc";
		if (i < SimHost.UiEditSignAt) return "npc_chat_text";
		if (i < SimHost.UiSignIndexAt) return "edit_sign";
		if (i < SimHost.UiMapAt) return "sign_index";
		if (i < SimHost.UiInvasionAt) return "map scalars";
		if (i < SimHost.UiReforgeAt) return "invasion block";
		if (i < SimHost.UiGuideAt) return "reforge row";
		if (i < SimHost.UiChestAt) return "guide row";
		if (i < SimHost.UiRecordAt) return "chest index";
		if (i < SimHost.UiRecordAt + 4) return "hover_sign_index";
		return "record (sign, hover and edit texts, active player and NPC map rows, pylons, revenge markers)";
	}

	private static void CheckUi()
	{
		byte[] got = SimHost.ReadUiBytes();
		if (got == null) { Miss("ui read failed at tick " + SimHost.Tick); return; }
		byte[] want = SimHost.BuildUi();
		_uiTicks++;
		_uiBytesCompared += want.Length;
		if (BitConverter.ToInt32(want, SimHost.UiTalkAt) >= 0) _uiTalkTicks++;
		if (want[SimHost.UiNpcChatAt + 1] != 0 || want[SimHost.UiNpcChatAt + 2] != 0) _uiChatTicks++;
		if (want[SimHost.UiNpcChatAt] != 0) _uiChatTruncTicks++;
		if (BitConverter.ToInt32(want, SimHost.UiSignIndexAt) >= 0) _uiSignTicks++;
		if (want[SimHost.UiEditSignAt] == 1) _uiEditTicks++;
		if (BitConverter.ToInt32(want, SimHost.UiRecordAt) >= 0) _uiHoverTicks++;
		// The record's three texts: any of them longer than 1024 bytes counts as a long-text tick.
		long at = SimHost.UiRecordAt + 4;
		bool longText = false;
		for (int t = 0; t < 3 && at + 4 <= want.Length; t++)
		{
			long n = BitConverter.ToUInt32(want, (int)at);
			if (n > 1024) longText = true;
			at += 4 + n;
		}
		if (longText) _uiLongTicks++;
		// Version 58 (length-prefixed): after the three texts, the active player rows, the active NPC rows, the pylons and the revenge markers,
		// each a u32 count and its entries, read from the managed truth.
		_uiMapPlayerRowsSeen += ListCount(want, ref at, SimHost.UiMapPlayerEntry);
		_uiMapNpcRowsSeen += ListCount(want, ref at, SimHost.UiMapNpcEntry);
		long pn = ListCount(want, ref at, SimHost.UiPylonEntry);
		if (pn > 0) _uiPylonTicks++;
		_uiPylonsSeen += pn;
		long rn = ListCount(want, ref at, SimHost.UiRevengeEntry);
		if (rn > 0) _uiRevengeTicks++;
		_uiRevengesSeen += rn;
		// Version 59: the invasion block, read from the managed truth (the same bytes are in the byte compare below).
		if (BitConverter.ToInt32(want, SimHost.UiInvasionAt) != -1) _uiInvasionTicks++;
		if (want[SimHost.UiInvasionAt + 16] == 1) _uiInvasionNearTicks++;
		_uiInvasionLastCount = BitConverter.ToUInt32(want, SimHost.UiInvasionAt + 17);
		// Version 60: the reforge and guide items and the chest index, read from the managed truth (the bytes are in the compare below).
		if (Main.reforgeItem.type != 0) _uiReforgeTicks++;
		if (Main.guideItem.type != 0) _uiGuideTicks++;
		int chestIndex = BitConverter.ToInt32(want, SimHost.UiChestAt);
		if (chestIndex >= 0) _uiChestTicks++;
		if (chestIndex < -1) _uiBankTicks++;
		// SNAP_UI_NEG=1 inverts the managed local slot byte, the talk NPC's first byte and the spawn tile x (the first map scalar): every tick
		// must then mismatch.
		if (UiNeg)
		{
			want[0] = (byte)(want[0] ^ 0xff);
			want[SimHost.UiTalkAt] = (byte)(want[SimHost.UiTalkAt] ^ 0xff);
			want[SimHost.UiMapAt] = (byte)(want[SimHost.UiMapAt] ^ 0xff);
		}
		if (got.Length != want.Length) { Miss("ui length got " + got.Length + " want " + want.Length + " at tick " + SimHost.Tick); return; }
		for (int i = 0; i < want.Length; i++)
		{
			if (got[i] == want[i]) continue;
			Miss("ui byte " + i + " (" + UiGroupName(i) + ") got " + got[i] + " want " + want[i] + " at tick " + SimHost.Tick);
			return;
		}
	}

	// SNAP_UI_FIXTURE=1: one line with each section's non-empty ticks, and a mismatch for every section that stayed empty (a vacuous run fails).
	private static void UiFixtureVerdict()
	{
		if (!SnapUiFixture.On) return;
		long delta = unchecked((long)(uint)(SnapUiFixture.CounterLast - SnapUiFixture.CounterFirst));
		var empty = new List<string>();
		if (SnapUiFixture.Ticks == 0) empty.Add("fixture never ran");
		if (_uiTalkTicks == 0) empty.Add("talk");
		if (_uiChatTicks == 0) empty.Add("npc chat");
		if (_uiLongTicks == 0) empty.Add("long text");
		if (_uiSignTicks == 0) empty.Add("sign open");
		if (_uiEditTicks == 0) empty.Add("sign edit");
		if (_uiHoverTicks == 0) empty.Add("sign hover");
		if (_uiPylonTicks == 0) empty.Add("pylon");
		if (_uiRevengeTicks == 0) empty.Add("revenge");
		if (_uiInvasionTicks == 0) empty.Add("invasion");
		if (_uiInvasionNearTicks == 0) empty.Add("invasion near");
		if (_uiReforgeTicks == 0) empty.Add("reforge item");
		if (_uiGuideTicks == 0) empty.Add("guide item");
		if (_uiChestTicks == 0) empty.Add("world chest");
		if (_uiBankTicks == 0) empty.Add("bank");
		if (delta < 2) empty.Add("report counter delta " + delta);
		if (SnapUiFixture.PlayerIconTicks == 0) empty.Add("player icon row");
		if (SnapUiFixture.NpcIconTicks == 0) empty.Add("npc icon row");
		if (SnapUiFixture.ScalarTicks == 0) empty.Add("map scalars");
		if (_uiMapPlayerRowsSeen == 0) empty.Add("listed player rows");
		if (_uiMapNpcRowsSeen == 0) empty.Add("listed npc rows");
		string verdict = empty.Count == 0 ? "NON-EMPTY: all sections" : "VACUOUS: " + string.Join(", ", empty);
		Console.WriteLine("[SIM] snapshot sweep ui fixture (SNAP_UI_FIXTURE): fixture ticks " + SnapUiFixture.Ticks + ", non-empty ticks: talk " + _uiTalkTicks + ", npc chat " + _uiChatTicks + ", long text " + _uiLongTicks + ", sign open " + _uiSignTicks + ", sign edit " + _uiEditTicks + ", sign hover " + _uiHoverTicks + ", pylon " + _uiPylonTicks + ", revenge " + _uiRevengeTicks + ", invasion " + _uiInvasionTicks + ", invasion near " + _uiInvasionNearTicks + ", reforge " + _uiReforgeTicks + ", guide " + _uiGuideTicks + ", world chest " + _uiChestTicks + ", bank " + _uiBankTicks + ", player icon " + SnapUiFixture.PlayerIconTicks + ", npc icon " + SnapUiFixture.NpcIconTicks + ", map scalars " + SnapUiFixture.ScalarTicks + "; reports " + SnapUiFixture.Reports + ", report counter " + SnapUiFixture.CounterFirst + " -> " + SnapUiFixture.CounterLast + " (delta " + delta + "); " + verdict);
		if (empty.Count > 0) Miss("ui fixture " + verdict);
	}

	private static void Miss(string what)
	{
		_mismatches++;
		if (_first.Count < 8) _first.Add(what);
	}

	internal static void Report()
	{
		if (!On) return;
		SmartCursorOracle.Report();
		Console.WriteLine("[SIM] snapshot sweep stations (v54): ticks " + _stTicks + ", ticks with a station set " + _stSet + ", station bits compared " + _stBits + (StationsNeg ? " (NEG)" : ""));
		UiFixtureVerdict();
		Console.WriteLine("[SIM] snapshot sweep ui (v60): ticks " + _uiTicks + ", bytes compared " + _uiBytesCompared + ", talk ticks " + _uiTalkTicks + ", npc chat ticks " + _uiChatTicks + " (truncated " + _uiChatTruncTicks + "), sign ticks " + _uiSignTicks + " (editing " + _uiEditTicks + ", hovered " + _uiHoverTicks + "), texts over 1024 bytes " + _uiLongTicks + " ticks, pylon ticks " + _uiPylonTicks + " (pylons " + _uiPylonsSeen + "), revenge ticks " + _uiRevengeTicks + " (markers " + _uiRevengesSeen + "), listed map rows player " + _uiMapPlayerRowsSeen + " npc " + _uiMapNpcRowsSeen + "), invasion ticks " + _uiInvasionTicks + " (near " + _uiInvasionNearTicks + ", last report count " + _uiInvasionLastCount + "), reforge ticks " + _uiReforgeTicks + ", guide ticks " + _uiGuideTicks + ", world chest ticks " + _uiChestTicks + ", bank ticks " + _uiBankTicks + (UiNeg ? " (NEG)" : ""));
		Console.WriteLine("[SIM] snapshot sweep: ticks " + _ticks + ", rows " + _rows + ", trail rows " + _trailRows + " (projectile " + _projTrailRows + "), trail points " + _trailPoints + ", player rows " + _playerRows + ", light rows " + _lightRows + ", item tables " + _itemTables + ", item rows " + _itemRowsChecked + " (non-empty " + _itemRowsNonEmpty + "), hotbar counts shown " + _hotbarCountsShown + ", containers " + _contTables + " (closed " + _contClosed + ", open chest " + _contOpenChest + ", open bank " + _contOpenBank + ", open shop " + _contOpenShop + ", npcShop ticks " + _contNpcShopTicks + "), container rows " + _contRowsChecked + " (non-empty chest " + _contChestNonEmpty + ", bank " + _contBankNonEmpty + ", shop " + _contShopNonEmpty + "), container scalars " + _contScalarsChecked + ", bank coin totals " + _contCoinsChecked + " (ticks with coins " + _contCoinTicks + "), shop custom prices " + _contCustomChecked + " (ticks with a custom price " + _contCustomTicks + ", rows " + _contCustomRows + "), pulse ticks " + _pulseTicks + " (slots active " + _pulseSlotsActive + ", bytes compared " + _pulseBytesCompared + "), client-effect ticks " + _cfxTicks + " (rows " + _cfxRowsCompared + ", skipped without SIM_EFFECTS " + _cfxSkippedTicks + "), mismatches " + _mismatches + (_first.Count == 0 ? "" : "; first: " + string.Join(" | ", _first)));
	}
}

// Version 49 (plan 70 8d2e part C): SNAP_CHEST_FIXTURE=1 (off by default, oracle copies only) makes the owner's container change so the
// sweep's open-container check is not vacuous. Every 100 ticks the phase cycles: a world chest open (the first chest with 3+ rows: rows
// 0-2 get wood with a stack and a colour), the owner's piggy bank open (its rows 0-2 likewise), then closed. The owner's voidVault,
// disableVoidBag and one chest-stack bit are set during the open phases. Managed writes only; the store takes them at the flush.
internal static class SnapChestFixture
{
	internal static readonly bool On = PortDiagEnv.Get("SNAP_CHEST_FIXTURE") == "1";
	internal static long Phases;

	internal static void Run()
	{
		if (!On) return;
		int slot = SimHost.ItemOwnerSlot();
		if (slot < 0) return;
		Player p = Main.player[slot];
		int phase = (int)((SimHost.Tick / 100) % 3);
		Phases++;
		if (phase == 2)
		{
			p.chest = -1;
			return;
		}
		Chest c = null;
		if (phase == 0)
		{
			for (int i = 0; i < ChestBridge.WorldChests && c == null; i++)
			{
				Chest cand = Main.chest[i];
				if (cand != null && !cand.bankChest && cand.item.Length >= 3) c = cand;
			}
			if (c == null) { p.chest = -1; return; }
			p.chest = Array.IndexOf(Main.chest, c);
			p.chestX = c.x;
			p.chestY = c.y;
		}
		else
		{
			c = p.bank;
			p.chest = -2;
		}
		p.disableVoidBag = 2;
		p.voidVaultInfo[0] = true;
		p.inventoryChestStack[5] = true;
		Item[] arr = c.item;
		for (int k = 0; k < 3; k++)
		{
			Item it = arr[k];
			if (it == null) { it = new Item(); arr[k] = it; }
			if (it.type != ItemID.Wood) it.SetDefaults(ItemID.Wood);
			it.stack = k + 1;
			it.color = new Microsoft.Xna.Framework.Color(10 * k + 1, 20, 30, 255);
		}
	}
}

// Version 50 (plan 70 8d2f, decision 52): SNAP_PULSE_FIXTURE=1 (off by default, oracle copies only) makes the blocked-slot pulse
// non-vacuous. Every 80 ticks vanilla's own ItemSlot.IndicateBlockedSlot refuses up to three of the owner's non-air slots (inventory
// 10-49 and the void bag 0-39), re-refuses the first one at +5 ticks (the clock restarts at 0), refuses the second at +20, and lets
// the pulses run out (40 ticks). A refusal of an air slot does nothing, as in vanilla (ItemSlot.AddPulseEffect drops it), so the
// fixture first puts a real item (IronBar x5) into each chosen slot that is empty. The picks are deterministic: the first two
// inventory slots from Inventory0 + 10 and the first void bag slot Bank4_0 + 0. Oracle copies only; the items are not restored.
internal static class SnapPulseFixture
{
	internal static readonly bool On = PortDiagEnv.Get("SNAP_PULSE_FIXTURE") == "1";
	private static long _ticks;
	private static readonly System.Collections.Generic.List<int> _picked = new System.Collections.Generic.List<int>();

	private static System.Reflection.FieldInfo _tableField, _itemInSlotField, _timeField, _slotRefField;
	private static System.Type _pulseType;

	// Vanilla's pulse tick (ItemSlot.UpdateInterface, ItemSlot.cs 517-523: time + 1, a pulse dropped at EffectDuration or when its slot
	// is air). The only caller is ItemSlot.UpdateInterface in Main.DoUpdate, inside `if (!dedServ)` (Main.cs 17142-17379), so the
	// dedicated server never ticks the table. Fixture only (SNAP_PULSE_FIXTURE=1): the same loop, run here once per tick.
	private static void TickPulses()
	{
		if (_tableField == null)
		{
			_pulseType = typeof(Terraria.UI.ItemSlot).GetNestedType("PulseEffect", System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.NonPublic);
			_tableField = typeof(Terraria.UI.ItemSlot).GetField("playerSlotPulseEffects", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Static);
			_itemInSlotField = _pulseType.GetField("itemInSlot", System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.Instance);
			_timeField = _pulseType.GetField("time", System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.Instance);
			_slotRefField = _pulseType.GetField("slotRef", System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.Instance);
		}
		System.Array table = (System.Array)_tableField.GetValue(null);
		if (table == null) return;
		for (int k = 0; k < table.Length; k++)
		{
			object e = table.GetValue(k);
			if (_itemInSlotField.GetValue(e) == null) continue;
			int t = (int)_timeField.GetValue(e) + 1;
			_timeField.SetValue(e, t);
			var slotRef = (Terraria.ID.PlayerItemSlotID.SlotReference)_slotRefField.GetValue(e);
			if (t >= 40 || slotRef.Item.IsAir) table.SetValue(System.Activator.CreateInstance(_pulseType), k);
			else table.SetValue(e, k);
		}
	}

	internal static void Run()
	{
		if (!On) return;
		long phase = _ticks++ % 80;
		TickPulses();
		// The item owner: the same helper as the snapshot's item table and container (SimHost.ItemOwnerSlot). Main.myPlayer is 255 on the
		// dedicated server, where Main.player[255] is inactive, so the fixture used to return here on every tick (SNAP_PULSE_FIXTURE void).
		int owner = SimHost.ItemOwnerSlot();
		if (owner < 0) return;
		Terraria.Player p = Terraria.Main.player[owner];
		if (p == null || !p.active) return;
		if (phase == 0)
		{
			_picked.Clear();
			for (int k = 10; k < 50 && _picked.Count < 2; k++) Pick(p, Terraria.ID.PlayerItemSlotID.Inventory0 + k);
			for (int k = 0; k < 40 && _picked.Count < 3; k++) Pick(p, Terraria.ID.PlayerItemSlotID.Bank4_0 + k);
			foreach (int id in _picked) Refuse(p, id);
		}
		else if (phase == 5 && _picked.Count > 0) Refuse(p, _picked[0]);
		else if (phase == 20 && _picked.Count > 1) Refuse(p, _picked[1]);
	}

	private static void Pick(Terraria.Player p, int id)
	{
		var slot = new Terraria.ID.PlayerItemSlotID.SlotReference(p, id);
		if (slot.Item.IsAir)
		{
			Terraria.Item it = new Terraria.Item();
			it.SetDefaults(Terraria.ID.ItemID.IronBar);
			it.stack = 5;
			slot.Item = it;
		}
		_picked.Add(id);
	}

	private static void Refuse(Terraria.Player p, int id)
	{
		Terraria.UI.ItemSlot.IndicateBlockedSlot(new Terraria.ID.PlayerItemSlotID.SlotReference(p, id));
	}
}

// Version 52 (plan 70 8d5b, decision 65): the container fixtures, fixture only (off by default, on the oracle copy). SNAP_BANK_FIXTURE=1
// sets the item owner's Player.chest to -2 (the piggy bank) each tick; SNAP_SHOP_FIXTURE=1 closes the chests (-1) and opens shop 1
// (creating and setting it up once, as OpenShop does). Both run before the flush, so the sweep compares the open state each tick.
internal static class SnapContainerFixture
{
	internal static readonly bool BankOn = PortDiagEnv.Get("SNAP_BANK_FIXTURE") == "1";
	internal static readonly bool ShopOn = PortDiagEnv.Get("SNAP_SHOP_FIXTURE") == "1";
	// Version 53 (decision 68): SNAP_CUSTOM_FIXTURE=1 (with SNAP_SHOP_FIXTURE=1) sets shop row 0's shopCustomPrice to 7 each tick, so the custom-price check has rows.
	internal static readonly bool CustomOn = PortDiagEnv.Get("SNAP_CUSTOM_FIXTURE") == "1";
	private const int ShopIndex = 1;

	internal static void Run()
	{
		if (!BankOn && !ShopOn) return;
		int slot = SimHost.ItemOwnerSlot();
		if (slot < 0) return;
		Player p = Main.player[slot];
		if (BankOn)
		{
			p.chest = -2;
			Main.SetNPCShopIndex(0);
			return;
		}
		p.chest = -1;
		if (Main.instance.shop[ShopIndex] == null)
		{
			Main.instance.shop[ShopIndex] = Chest.CreateShop();
			Main.instance.shop[ShopIndex].SetupShop(ShopIndex);
		}
		Main.SetNPCShopIndex(ShopIndex);
		if (CustomOn)
		{
			Item first = Main.instance.shop[ShopIndex].item[0];
			if (first != null) first.shopCustomPrice = 7;
		}
	}
}

// Plan 70 8d6e (decision 74; the end-of-8d sweep's non-vacuity fixture, user decision 2026-12-15): SNAP_STATIONS_FIXTURE=1 (off by
// default, oracle copies only) makes the crafting stations non-vacuous. The oracle world has no station near the owner, and vanilla
// computes Player.adjTile only while the inventory is open or a station is used, so the sweep saw zero set bits. Each tick the owner
// gets station tiles 17 (furnace), 18 (workbench), 77 (hellforge) and 114 (tinkerer's workshop) in its reach box, and one liquid tile
// each of water, honey and lava (liquid 255). Vanilla's Player.AdjTiles() then computes adjTile and the three liquid flags from them,
// as the managed player does; the snapshot carries that. Managed writes only (through TileGridBridge, as the other fixtures do).
internal static class SnapStationsFixture
{
	internal static readonly bool On = PortDiagEnv.Get("SNAP_STATIONS_FIXTURE") == "1";
	private static readonly int[] Stations = { 17, 18, 77, 114 };
	internal static long Ticks;

	internal static void Run()
	{
		if (!On) return;
		int slot = SimHost.ItemOwnerSlot();
		if (slot < 0) return;
		Player p = Main.player[slot];
		int x = (int)(p.Center.X / 16f), y = (int)(p.Center.Y / 16f);
		for (int k = 0; k < Stations.Length; k++) SetTile(x + 2 + (k % 2), y - 1 - (k / 2), Stations[k], 0, 0);
		SetTile(x - 2, y - 1, -1, 255, 0);
		SetTile(x - 3, y - 1, -1, 255, 2);
		SetTile(x + 3, y - 3, -1, 255, 1);
		p.AdjTiles();
		Ticks++;
	}

	// type -1 keeps the tile's block; liquid 0 keeps its liquid. Copies the current tile, so nothing else changes.
	private static void SetTile(int x, int y, int type, int liquid, int liquidType)
	{
		if (x < 1 || y < 1 || x >= Main.maxTilesX - 1 || y >= Main.maxTilesY - 1) return;
		Tile t = new Tile();
		if (Main.tile[x, y] != null) t.CopyFrom(Main.tile[x, y]);
		if (type >= 0) { t.active(true); t.type = (ushort)type; t.frameX = 0; t.frameY = 0; }
		if (liquid > 0) { t.liquid = 255; t.liquidType(liquidType); }
		TileGridBridge.Assign(Main.tile, x, y, t);
		TileGridBridge.Resync(Main.tile, x, y);
	}
}

// Version 53 (plan 70 8d5d, decision 68; the coin non-vacuity fixture): SNAP_COINS_FIXTURE=1 (off by default, oracle copies only) opens the
// owner's piggy bank each tick (as SNAP_BANK_FIXTURE does) and puts coins in its first rows: 50 copper, 20 silver, 3 gold. The four bank
// totals are then non-zero, so the sweep's "ticks with coins" counts. Managed writes only; the store takes them at the flush.
internal static class SnapCoinsFixture
{
	internal static readonly bool On = PortDiagEnv.Get("SNAP_COINS_FIXTURE") == "1";
	internal static long Ticks;

	internal static void Run()
	{
		if (!On) return;
		int slot = SimHost.ItemOwnerSlot();
		if (slot < 0) return;
		Player p = Main.player[slot];
		p.chest = -2;
		Main.SetNPCShopIndex(0);
		Item[] arr = p.bank.item;
		Put(arr, 0, ItemID.CopperCoin, 50);
		Put(arr, 1, ItemID.SilverCoin, 20);
		Put(arr, 2, ItemID.GoldCoin, 3);
		Ticks++;
	}

	private static void Put(Item[] arr, int k, int type, int stack)
	{
		Item it = arr[k];
		if (it == null) { it = new Item(); arr[k] = it; }
		if (it.type != type) it.SetDefaults(type);
		it.stack = stack;
	}
}

// Version 51 (plan 70 8d3d, decision 56; kinds 24 and 25 since 8d5e, decision 69; the client-effect non-vacuity fixture): SNAP_CFX_FIXTURE=1
// (off by default, oracle copies only, and PLAYER_LIVE=1: the coin and glow producers are native player entries) makes the section carry
// rows. A 60-tick cycle: tick 0 opens the first world chest with 3+ rows (the owner's chest changes from -1 to a chest, so the native
// ChestChangeEvents step queues the glow-clear flag row, kind 25) and puts 5 copper into the owner's coin slot (inventory 58) and 10
// copper into chest row 0; tick 1 runs vanilla's ChestUI.QuickStack and ChestUI.DepositAll, whose native entries queue the coin-state
// rows (kind 24) and the glows; tick 30 closes the chest (-1). The calls go through the vanilla UI, so each one takes the native path
// exactly as a click does. Errors are counted and the first three printed; nothing is swallowed.
internal static class SnapCfxFixture
{
	internal static readonly bool On = PortDiagEnv.Get("SNAP_CFX_FIXTURE") == "1";
	internal static long Cycles, Errors;

	internal static void Run()
	{
		if (!On || !SimHost.On) return;
		int slot = SimHost.ItemOwnerSlot();
		if (slot < 0) return;
		Player p = Main.player[slot];
		long phase = SimHost.Tick % 60;
		if (phase == 0)
		{
			Cycles++;
			Chest c = null;
			int idx = -1;
			for (int i = 0; i < ChestBridge.WorldChests && c == null; i++)
			{
				Chest cand = Main.chest[i];
				if (cand != null && !cand.bankChest && cand.item.Length >= 3) { c = cand; idx = i; }
			}
			if (c == null) return;
			p.chest = idx;
			p.chestX = c.x;
			p.chestY = c.y;
			Put(p.inventory, 58, ItemID.CopperCoin, 5);
			Put(c.item, 0, ItemID.CopperCoin, 10);
		}
		else if (phase == 1 && p.chest >= 0)
		{
			Guard(() => Terraria.UI.ChestUI.QuickStack());
			Guard(() => Terraria.UI.ChestUI.DepositAll());
		}
		else if (phase == 30)
		{
			p.chest = -1;
		}
	}

	private static void Put(Item[] arr, int k, int type, int stack)
	{
		Item it = arr[k];
		if (it == null) { it = new Item(); arr[k] = it; }
		if (it.type != type) it.SetDefaults(type);
		it.stack = stack;
	}

	private static void Guard(Action call)
	{
		try { call(); }
		catch (Exception e)
		{
			Errors++;
			if (Errors <= 3) Console.WriteLine("[SNAP-CFX-FIXTURE] error: " + e.GetType().Name + ": " + e.Message);
		}
	}
}

// Plan 70 "8 gate run B" (2026-12-17; the UI and invasion non-vacuity fixture, user decision E3): SNAP_UI_FIXTURE=1 (off by default, oracle
// slot copies only) fills the sections of the v55-v59 UI snapshot that the oracle world leaves empty, through the game's own managed
// members only: the talk NPC and its chat text (short and over 1024 bytes), an open, a hovered and an edited sign, a pylon, a revenge
// marker, a started invasion (invasionType, invasionSize, invasionSizeStart, the bar mode, Main.ReportInvasionProgress called twice per
// phase, one identical repeat, so the v59 report counter moves) with the near flag toggled, the player and NPC map icon rows (a last
// death point, a town NPC head) and the map scalars (spawn point, the two potion of return positions). It runs in EndTick before the
// publish like the other fixtures, so the pushed bytes and the managed truth both see it. Nothing is written to a save: the oracle
// copy is a slot copy and the fixture never calls a save. invasionX stays 0 (no spawn, no warning). The sweep's report line
// "snapshot sweep ui fixture" shows each section's non-empty ticks and fails (a mismatch) when one stayed empty.
internal static class SnapUiFixture
{
	internal static readonly bool On = PortDiagEnv.Get("SNAP_UI_FIXTURE") == "1";
	internal static long Ticks, Reports, PlayerIconTicks, NpcIconTicks, ScalarTicks;
	internal static uint CounterFirst, CounterLast;
	private static bool _started, _spawnTried, _signMade;
	private static int _signIndex = -1;
	private static string _longText;
	private static readonly System.Reflection.FieldInfo TalkField = typeof(Player).GetField("<talkNPC>k__BackingField", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance);
	private static readonly System.Reflection.FieldInfo MarkersField = typeof(CoinLossRevengeSystem).GetField("_markers", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance);

	internal static void Run()
	{
		if (!On) return;
		int slot = SimHost.ItemOwnerSlot();
		if (slot < 0) return;
		Player p = Main.player[slot];
		int phase = (int)((SimHost.Tick / 50) % 4);
		if (!_started)
		{
			_started = true;
			CounterFirst = SimHost.InvasionReportCount;
			BuildLongText();
			// A started invasion (type 1, goblins) that never reaches the spawn: invasionX 0, a far warning count.
			Main.invasionType = 1;
			Main.invasionSize = 100;
			Main.invasionSizeStart = 100;
			Main.invasionX = 0.0;
			Main.invasionWarn = 1 << 30;
			Main.invasionProgressMode = 2;
		}
		// Version 60: a reforge item in phase 1 and a guide item in phase 2 (types 1 and 2), and the first chest with a managed Chest object as
		// the open chest in phases 1 and 2 (else -1). Phase = (Tick / 50) % 4, the same cycle as the talk and sign rows.
		Item reforge = new Item();
		reforge.SetDefaults(1);
		Item guide = new Item();
		guide.SetDefaults(2);
		Main.reforgeItem = phase == 1 ? reforge : new Item();
		Main.guideItem = phase == 2 ? guide : new Item();
		int chestIndex = -1;
		for (int i = 0; i < Main.chest.Length && chestIndex < 0; i++) if (Main.chest[i] != null) chestIndex = i;
		p.chest = (phase == 1 || phase == 2) ? chestIndex : -1;
		// A town NPC (the merchant, type 17) for the head icon and the talk: the first active one, else one spawned once.
		int npcIndex = FindTownNpc();
		if (npcIndex < 0 && !_spawnTried)
		{
			_spawnTried = true;
			int x = (int)(p.Center.X / 16f) + 6, y = (int)(p.Center.Y / 16f);
			NPC.NewNPC(p.GetNPCSource_TileInteraction(x, y), x * 16, y * 16, 17);
			npcIndex = FindTownNpc();
		}
		// The sign: a free slot from the end of the table, made once.
		if (!_signMade)
		{
			_signMade = true;
			for (int i = Terraria.Sign.maxSigns - 1; i >= 0; i--)
				if (Main.sign[i] == null) { _signIndex = i; break; }
			if (_signIndex >= 0) Main.sign[_signIndex] = new Terraria.Sign { x = 3, y = 3, text = _longText };
		}
		// Talk and chat: phases 0 to 2 talk (the text is long in phase 1), phase 3 is closed.
		if (TalkField != null) TalkField.SetValue(p, phase < 3 && npcIndex >= 0 ? npcIndex : -1);
		Main.npcChatText = phase == 0 ? "Hello there, traveler." : phase == 1 ? _longText : phase == 2 ? "Edited sign line." : "";
		// Signs: open in phases 1 and 2 (edited in phase 2), hovered in phases 0 and 2.
		p.sign = (phase == 1 || phase == 2) ? _signIndex : -1;
		Main.editSign = phase == 2 && _signIndex >= 0;
		Main.signHover = (phase == 0 || phase == 2) ? _signIndex : -1;
		// Pylons and one revenge marker (far from every player, an uninvaded type: the respawn check never fires).
		if (Main.PylonSystem != null)
		{
			Main.PylonSystem.AddForClient(new TeleportPylonInfo { PositionInTiles = new Terraria.DataStructures.Point16(500, 300), TypeOfPylon = TeleportPylonType.SurfacePurity });
			Main.PylonSystem.AddForClient(new TeleportPylonInfo { PositionInTiles = new Terraria.DataStructures.Point16(600, 310), TypeOfPylon = TeleportPylonType.Jungle });
		}
		if (NPC.RevengeManager != null && MarkersField != null && (RevengeBridge.Live ? RevengeBridge.Count : ((System.Collections.IList)MarkersField.GetValue(NPC.RevengeManager)).Count) == 0)
		{
			var ms = new System.IO.MemoryStream();
			var w = new System.IO.BinaryWriter(ms);
			w.Write(777); w.Write(1000f); w.Write(1000f); w.Write(1); w.Write(0.5f); w.Write(1); w.Write(1); w.Write(1000000); w.Write(100f); w.Write(false);
			w.Flush();
			ms.Position = 0;
			NPC.RevengeManager.AddMarkerFromReader(new System.IO.BinaryReader(ms));
		}
		// Map scalars and the player icon row.
		p.SpawnX = 123; p.SpawnY = 456;
		p.PotionOfReturnHomePosition = new Microsoft.Xna.Framework.Vector2(1000f, 2000f);
		p.PotionOfReturnOriginalUsePosition = new Microsoft.Xna.Framework.Vector2(1500f, 2500f);
		p.showLastDeath = true;
		p.lastDeathPostion = new Microsoft.Xna.Framework.Vector2(3000f, 4000f);
		ScalarTicks++;
		PlayerIconTicks++;
		if (npcIndex >= 0 && TownNPCProfiles.GetHeadIndexSafe(Main.npc[npcIndex]) > 0) NpcIconTicks++;
		// The invasion: a report every 50 ticks and its identical repeat the next tick, and at the first tick; the near flag follows the phase
		// (the game's own poll clears it each tick before this runs, so it is set here, after the poll).
		long into = SimHost.Tick % 50;
		if (Ticks == 0 || into == 0 || into == 1)
		{
			int progress = (int)(((SimHost.Tick / 50) * 7) % 90);
			if (into == 1) progress = (int)((((SimHost.Tick - 1) / 50) * 7) % 90);
			Main.ReportInvasionProgress(progress, 100, 4, phase);
			Reports++;
		}
		Main.invasionProgressNearInvasion = (phase % 2) == 1;
		CounterLast = SimHost.InvasionReportCount;
		Ticks++;
	}

	private static void BuildLongText()
	{
		var sb = new System.Text.StringBuilder();
		for (int i = 0; sb.Length < 1500; i++) sb.Append("A long chat line number ").Append(i).Append(" for the over-1024-byte text check. ");
		_longText = sb.ToString();
	}

	private static int FindTownNpc()
	{
		for (int i = 0; i < Main.maxNPCs; i++)
			if (Main.npc[i].active && Main.npc[i].townNPC && TownNPCProfiles.GetHeadIndexSafe(Main.npc[i]) > 0) return i;
		return -1;
	}
}
