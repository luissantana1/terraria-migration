using System;
using System.Collections.Generic;
using System.Reflection;
using Microsoft.Xna.Framework.Input;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Achievements;
using Terraria.ID;
using Terraria.UI;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// Plan 70 8d2a-4a/4b/4c: the click battery. 8d2a-4c adds the effects (ItemSlot.OnItemTransferred and AchievementsHelper.OnItemPickup,
// recorded per arm and compared in order), the pending-actions, tile-entity and shop-cursor states and the managed-only states. Each state is built twice on the census player (acting as the local player):
// vanilla's managed ItemSlot.RightClickCSharp or LeftClickCSharp, then the wrapper (native entry 896 or 897 when it admits
// the state). Every inventory row, the carried item and Main.stackSplit are compared after the click (packed item records,
// byte for byte). Prints `[SLOT-BATTERY] states N, native N, declined N, failed N, mismatches N` and one line per mismatch.
internal static unsafe class SlotClickBattery
{
	private sealed class State
	{
		internal string Name; internal int Context, Slot; internal bool ExpectNative = true;
		internal Action<Item[], int> Setup; // (inventory, slot) -> fills the slot and others
		internal Func<Item> Mouse = () => new Item();
		internal int Split, Fast, Anim; internal bool Right = true, Release = true;
		// Plan 70 8d2a-4b: a left click (ItemSlot.LeftClick, entry 897), the cursor override, the item time and the keys held.
		internal bool Left; internal int Cursor, Time; internal Keys[] Held;
		// 8d2a-4c: a carried item in FakeCursorItem (pending inventory actions), a TileEntity anchor (shift path), a managed-only context.
		internal bool Pending, Tile, Managed;
		// 8d2b: the alternate click (kind D). Alt: the cursor value is vanilla's GetAlternateClickAction for the state (the choice
		// made by OverrideHover). Forced: ItemSlot.ShiftForcedOn (the gamepad hint's). Trash: the trash row. Chest: a chest is open.
		internal bool Alt, Forced, Chest; internal Func<Item> Trash = () => new Item();
		internal int Resolved; // the cursor value the click ran with (set by Build)
		// 8d2c: a right click that is an equipment branch (kind E, entry 900) counts on 900; the others on 896.
		internal bool Equip;
	}

	// 8d2a-4c: a harness-only tile entity; PerformShiftClickAction is the base's (false), so the managed body runs.
	private sealed class BattTileEntity : TileEntity { }
	private const int TileEntityId = 9000;

	// 8d2a-4c: the effects of one arm, in order (ItemSlot.AnnounceTransfer's event and AchievementsHelper.NotifyItemPickup's event).
	private static List<string> _fx = new List<string>();
	private static void OnTransfer(ItemSlot.ItemTransferInfo info) => _fx.Add("announce type " + info.ItemType + " amount " + info.TransferAmount + " from " + info.FromContenxt + " to " + info.ToContext);
	private static void OnPickup(Player player, short type, int stack) => _fx.Add("notify type " + type + " stack " + stack);

	private static Item It(int type, int stack, bool fav = false, byte prefix = 0, bool shiny = false)
	{
		Item i = new Item();
		i.SetDefaults(type);
		i.stack = stack;
		i.favorited = fav;
		i.prefix = prefix;
		i.newAndShiny = shiny;
		return i;
	}

	private static List<State> States()
	{
		var l = new List<State>();
		void Add(string n, int ctx, int slot, Func<Item> inv, Func<Item> mouse = null, int split = 0, int fast = 0, int anim = 0, bool right = true, bool release = true, bool native = true, bool pending = false, bool managed = false)
			=> l.Add(new State { Name = n, Context = ctx, Slot = slot, Setup = (a, s) => { a[s] = inv(); a[(s + 7) % 50] = It(ItemID.Wood, 33); }, Mouse = mouse ?? (() => new Item()), Split = split, Fast = fast, Anim = anim, Right = right, Release = release, ExpectNative = native, Pending = pending, Managed = managed });
		Add("empty mouse, stack 10", 0, 10, () => It(ItemID.DirtBlock, 10));
		Add("empty mouse, stack 1", 0, 11, () => It(ItemID.DirtBlock, 1));
		Add("empty mouse, favourite stack 1", 0, 12, () => It(ItemID.DirtBlock, 1, true));
		Add("empty mouse, favourite stack 5", 0, 13, () => It(ItemID.DirtBlock, 5, true));
		Add("same type in mouse", 0, 14, () => It(ItemID.DirtBlock, 10), () => It(ItemID.DirtBlock, 3));
		Add("same type, mouse at max stack", 0, 15, () => It(ItemID.DirtBlock, 10), () => It(ItemID.DirtBlock, 999));
		Add("different type in mouse", 0, 16, () => It(ItemID.DirtBlock, 10), () => It(ItemID.StoneBlock, 3));
		Add("same type, different prefix", 0, 17, () => It(ItemID.Shuriken, 10, false, 0), () => It(ItemID.Shuriken, 3, false, 1));
		Add("split gate 2", 0, 18, () => It(ItemID.DirtBlock, 10), () => It(ItemID.DirtBlock, 3), split: 2);
		Add("split cooldown 1", 0, 19, () => It(ItemID.DirtBlock, 10), () => It(ItemID.DirtBlock, 3), split: 1);
		Add("super fast stack 3", 0, 20, () => It(ItemID.DirtBlock, 10), fast: 3);
		Add("super fast stack drains the slot", 0, 21, () => It(ItemID.DirtBlock, 2), fast: 4);
		Add("super fast stack, mouse nearly full", 0, 22, () => It(ItemID.DirtBlock, 10), () => It(ItemID.DirtBlock, 998), fast: 4);
		Add("ammo context 2, arrows", 2, 54, () => It(ItemID.WoodenArrow, 40));
		Add("ammo context 2, last arrow", 2, 55, () => It(ItemID.WoodenArrow, 1));
		Add("ammo context 2, same in mouse", 2, 56, () => It(ItemID.WoodenArrow, 5), () => It(ItemID.WoodenArrow, 5));
		Add("air slot, empty mouse", 0, 23, () => new Item());
		Add("air slot, item in mouse", 0, 24, () => new Item(), () => It(ItemID.DirtBlock, 5));
		Add("single item (pickaxe)", 0, 25, () => It(ItemID.IronPickaxe, 1));
		Add("single item with favourite", 0, 26, () => It(ItemID.IronPickaxe, 1, true));
		Add("coins", 0, 27, () => It(ItemID.GoldCoin, 7));
		Add("new and shiny", 0, 28, () => It(ItemID.DirtBlock, 4, false, 0, true));
		Add("animation running", 0, 29, () => It(ItemID.DirtBlock, 4, false, 0, true), anim: 5);
		Add("button not down", 0, 30, () => It(ItemID.DirtBlock, 4, false, 0, true), right: false);
		Add("last slot of the grid", 0, 49, () => It(ItemID.DirtBlock, 4));
		// 8d2c: the equipment branches of RightClick (context 0, the mouse air or not stackable) are kind E (entry 900).
		void AddE(string n, int ctx, int slot, Func<Item> inv, Func<Item> mouse = null, bool release = true, bool right = true, bool native = true, bool pending = false, int anim = 0)
		{ Add(n, ctx, slot, inv, mouse, 0, 0, anim, right, release, native, pending); l[l.Count - 1].Equip = true; }
		AddE("E helmet, empty mouse (equip swap, entry 900)", 0, 31, () => It(ItemID.IronHelmet, 1));
		AddE("E helmet, button held (branch returns, nothing changes)", 0, 32, () => It(ItemID.IronHelmet, 1), release: false);
		AddE("E helmet, carried dirt in mouse (equip swap)", 0, 52, () => It(ItemID.IronHelmet, 1), () => It(ItemID.DirtBlock, 3));
		AddE("E helmet, pending inventory actions (nothing changes)", 0, 41, () => It(ItemID.IronHelmet, 1), pending: true);
		AddE("E helmet, item animation running (new and shiny cleared)", 0, 42, () => It(ItemID.IronHelmet, 1, false, 0, true), anim: 5);
		AddE("E helmet, new and shiny", 0, 43, () => It(ItemID.IronHelmet, 1, false, 0, true));
		AddE("E accessory, empty mouse (equip swap)", 0, 44, () => It(ItemID.HermesBoots, 1));
		AddE("E armour with a dye, empty mouse (DyeSwap)", 0, 45, () => { Item i = It(ItemID.IronHelmet, 1); i.dye = 1; return i; });
		// 8d2c2 (decision 39): the misc equips (projHook 16, mount 17, pet 20) reach AchievementsHelper.HandleOnEquip, which returns at once
		// on a host without an achievements manager (the rewriter mode achievements-server-guard). Before the guard they threw here.
		AddE("E grappling hook, empty mouse (misc equip, projHook 16)", 0, 46, () => It(ItemID.GrapplingHook, 1));
		AddE("E mount item 1914, empty mouse (misc equip, mount 17)", 0, 51, () => It(1914, 1));
		AddE("E light pet ZephyrFish, empty mouse (misc equip, light pet 20)", 0, 53, () => It(ItemID.ZephyrFish, 1));
		AddE("E item swap 4131 (TryItemSwap)", 0, 47, () => It(4131, 1));
		AddE("E item swap 5325 (TryItemSwap, reverse)", 0, 48, () => It(5325, 1));
		AddE("E item swap 5059 (TryItemSwap)", 0, 39, () => It(5059, 1));
		AddE("E item swap 4131, carried item in mouse", 0, 40, () => It(4131, 1), () => It(ItemID.DirtBlock, 2));
		AddE("E item swap 4131, button held", 0, 50, () => It(4131, 1), release: false);
		Add("helmet stack 2, empty mouse", 0, 33, () => { Item i = It(ItemID.IronHelmet, 2); i.maxStack = 2; return i; });
		Add("openable bag (managed)", 0, 34, () => It(ItemID.WoodenCrate, 3), native: false);
		Add("openable bag, same in mouse", 0, 35, () => It(ItemID.WoodenCrate, 3), () => It(ItemID.WoodenCrate, 1));
		AddE("E dye item, empty mouse (equip branch: CanBeEquipped is true for a dye, SwapEquip runs)", 0, 37, () => It(ItemID.RedDye, 1));
		Add("ammo context 2, equippable helmet", 2, 57, () => It(ItemID.IronHelmet, 1));
		// 8d2a-4c: pending inventory actions (a carried item in FakeCursorItem) and the trash context (managed only: the wrapper
		// admits contexts 0 and 2, so the entry is not called; counted as managed).
		Add("pending: FakeCursorItem holds an item", 0, 38, () => It(ItemID.DirtBlock, 4), () => It(ItemID.StoneBlock, 2), pending: true);
		Add("trash context 6, managed only", 6, 0, () => It(ItemID.DirtBlock, 4), managed: true);
		// ---- 8d2a-4b: ItemSlot.LeftClick (release states unless named) ----
		void AddL(string n, int ctx, int slot, Func<Item> inv, Func<Item> mouse = null, int anim = 0, bool release = true, bool native = true, int cursor = 0, Keys[] held = null, int time = 0, bool pending = false, bool tile = false, bool managed = false)
			=> l.Add(new State { Name = n, Left = true, Context = ctx, Slot = slot, Setup = (a, s) => { a[s] = inv(); a[(s + 7) % 50] = It(ItemID.Wood, 33); }, Mouse = mouse ?? (() => new Item()), Anim = anim, Time = time, Release = release, ExpectNative = native, Cursor = cursor, Held = held, Pending = pending, Tile = tile, Managed = managed });
		AddL("L empty mouse, stack 10", 0, 10, () => It(ItemID.DirtBlock, 10));
		AddL("L empty mouse, stack 1", 0, 11, () => It(ItemID.DirtBlock, 1));
		AddL("L empty mouse, favourite stack 1", 0, 12, () => It(ItemID.DirtBlock, 1, true));
		AddL("L empty mouse, favourite stack 5", 0, 13, () => It(ItemID.DirtBlock, 5, true));
		AddL("L same type merge", 0, 14, () => It(ItemID.DirtBlock, 10), () => It(ItemID.DirtBlock, 3));
		AddL("L same type, slot at max stack", 0, 15, () => It(ItemID.DirtBlock, 999), () => It(ItemID.DirtBlock, 20));
		AddL("L same type, overflow at max stack", 0, 16, () => It(ItemID.DirtBlock, 990), () => It(ItemID.DirtBlock, 20));
		AddL("L same type, mouse at max stack", 0, 17, () => It(ItemID.DirtBlock, 10), () => It(ItemID.DirtBlock, 999));
		AddL("L different type, swap", 0, 18, () => It(ItemID.DirtBlock, 10), () => It(ItemID.StoneBlock, 3));
		AddL("L same type, different prefix, swap", 0, 19, () => It(ItemID.Shuriken, 10, false, 0), () => It(ItemID.Shuriken, 3, false, 1));
		AddL("L favourites on both sides, merge", 0, 20, () => It(ItemID.DirtBlock, 10, true), () => It(ItemID.DirtBlock, 3, true));
		AddL("L favourite in slot, carried plain, swap", 0, 21, () => It(ItemID.DirtBlock, 10, true), () => It(ItemID.StoneBlock, 3));
		AddL("L coins into empty mouse", 0, 27, () => It(ItemID.GoldCoin, 7));
		AddL("L air slot, empty mouse", 0, 23, () => new Item());
		AddL("L air slot, item in mouse", 0, 24, () => new Item(), () => It(ItemID.DirtBlock, 5));
		AddL("L single item (pickaxe)", 0, 25, () => It(ItemID.IronPickaxe, 1));
		AddL("L new and shiny, release", 0, 28, () => It(ItemID.DirtBlock, 4, false, 0, true));
		AddL("L last slot of the grid", 0, 57, () => It(ItemID.DirtBlock, 4), () => It(ItemID.DirtBlock, 2));
		AddL("L button not released", 0, 30, () => It(ItemID.DirtBlock, 4, false, 0, true), release: false);
		AddL("L animation running", 0, 29, () => It(ItemID.DirtBlock, 4, false, 0, true), anim: 5, time: 5);
		AddL("L item time running", 0, 40, () => It(ItemID.DirtBlock, 4), time: 3);
		AddL("L shift held, merge", 0, 41, () => It(ItemID.DirtBlock, 10), () => It(ItemID.DirtBlock, 3), held: new[] { Keys.LeftShift });
		AddL("L control held, swap", 0, 42, () => It(ItemID.DirtBlock, 10), () => It(ItemID.StoneBlock, 3), held: new[] { Keys.LeftControl });
		AddL("L shift and control held, empty mouse", 0, 43, () => It(ItemID.DirtBlock, 10), held: new[] { Keys.LeftShift, Keys.LeftControl });
		AddL("L ammo context 2, arrows into empty mouse", 2, 54, () => It(ItemID.WoodenArrow, 40));
		AddL("L ammo context 2, same arrows merge", 2, 56, () => It(ItemID.WoodenArrow, 5), () => It(ItemID.WoodenArrow, 5));
		AddL("L ammo context 2, helmet in mouse (does not fit: no change)", 2, 55, () => It(ItemID.WoodenArrow, 5), () => It(ItemID.IronHelmet, 1));
		AddL("L cursor override 3, release (favourite toggle, entry 899)", 0, 33, () => It(ItemID.DirtBlock, 4), cursor: 3);
		AddL("L cursor override set, button not released (native)", 0, 36, () => It(ItemID.DirtBlock, 4), release: false, cursor: 3);
		// 8d2a-4c: pending actions; the tile-entity shift path (anchor set, shift held: the flag, decline on release); the sell
		// cursor 10 (a harness shop chest, decline on release); the trash context (managed only).
		AddL("L pending: FakeCursorItem holds an item", 0, 38, () => It(ItemID.DirtBlock, 4), () => It(ItemID.StoneBlock, 2), pending: true);
		AddL("L tile entity anchor, shift held, release (decline)", 0, 44, () => It(ItemID.DirtBlock, 4), () => It(ItemID.StoneBlock, 2), held: new[] { Keys.LeftShift }, tile: true, native: false);
		AddL("L tile entity anchor, shift held, button not released (native)", 0, 45, () => It(ItemID.DirtBlock, 4), release: false, held: new[] { Keys.LeftShift }, tile: true);
		AddL("L cursor override 10 sell, release (decline)", 0, 46, () => It(ItemID.DirtBlock, 4), cursor: 10, native: false);
		AddL("L trash context 6, managed only", 6, 0, () => It(ItemID.DirtBlock, 4), managed: true);
		// ---- 8d2b: the alternate click, trash (ItemSlot.OverrideLeftClick case 6; kind D, entry 898) ----
		// The cursor value of each Alt state is vanilla's GetAlternateClickAction for the state (OverrideHover's choice).
		void AddD(string n, int ctx, int slot, Func<Item> inv, Func<Item> mouse = null, Func<Item> trash = null, bool alt = true, int cursor = 0, Keys[] held = null, bool forced = false, bool chest = false, bool tile = false, bool pending = false, bool native = true, bool release = true)
			=> l.Add(new State { Name = n, Left = true, Context = ctx, Slot = slot, Setup = (a, s) => { a[s] = inv(); a[(s + 7) % 50] = It(ItemID.Wood, 33); }, Mouse = mouse ?? (() => new Item()), Trash = trash ?? (() => new Item()), Alt = alt, Cursor = cursor, Held = held, Forced = forced, Chest = chest, Tile = tile, Pending = pending, ExpectNative = native, Release = release });
		AddD("D trash, ShiftForcedOn (gamepad hint), slot 10", 0, 10, () => It(ItemID.DirtBlock, 10), forced: true);
		AddD("D trash, shift held, slot 12 (carried item in mouse)", 0, 12, () => It(ItemID.DirtBlock, 10), () => It(ItemID.StoneBlock, 3), held: new[] { Keys.LeftShift });
		AddD("D trash, shift held, ammo context 2", 2, 54, () => It(ItemID.WoodenArrow, 40), held: new[] { Keys.LeftShift });
		AddD("D trash, shift held, trash row full", 0, 13, () => It(ItemID.DirtBlock, 5), trash: () => It(ItemID.StoneBlock, 9), held: new[] { Keys.LeftShift });
		AddD("D trash, shift held, trash row empty", 0, 14, () => It(ItemID.IronPickaxe, 1), held: new[] { Keys.LeftShift });
		AddD("D trash, shift held, new and shiny", 0, 15, () => It(ItemID.DirtBlock, 4, false, 0, true), held: new[] { Keys.LeftShift });
		AddD("D trash, shift held, prefixed stack", 0, 16, () => It(ItemID.Shuriken, 10, false, 3), held: new[] { Keys.LeftShift });
		AddD("D no action: shift held, favourite (choice null, pick path)", 0, 17, () => It(ItemID.DirtBlock, 4, true), held: new[] { Keys.LeftShift }, alt: true, native: true);
		AddD("D favourite with cursor 6 (declined: favourite)", 0, 18, () => It(ItemID.DirtBlock, 4, true), cursor: 6, alt: false, native: false);
		AddD("D air slot with cursor 6 (declined: air)", 0, 19, () => new Item(), cursor: 6, alt: false, native: false);
		AddD("D chest open, cursor 6 (declined: menu)", 0, 20, () => It(ItemID.DirtBlock, 4), cursor: 6, alt: false, chest: true, native: false);
		AddD("D tile entity anchor, shift held, cursor 6 (declined: tile)", 0, 21, () => It(ItemID.DirtBlock, 4), cursor: 6, alt: false, held: new[] { Keys.LeftShift }, tile: true, native: false);
		AddD("D pending, cursor 6 (nothing changes)", 0, 22, () => It(ItemID.DirtBlock, 4, false, 0, true), cursor: 6, alt: false, pending: true, native: true);
		AddD("D button not released, cursor 6 (pick path, no trash)", 0, 23, () => It(ItemID.DirtBlock, 4), cursor: 6, alt: false, release: false, native: true);
		AddD("D cursor 6 on the grid's last slot", 0, 57, () => It(ItemID.DirtBlock, 4), cursor: 6, alt: false, native: true);
		// ---- 8d2b kind A: the favourite toggle (ItemSlot.OverrideLeftClick case 3, entry 899) ----
		AddL("A favourite on, stack 4", 0, 34, () => It(ItemID.DirtBlock, 4), cursor: 3);
		AddL("A favourite off, stack 4", 0, 35, () => It(ItemID.DirtBlock, 4, true), cursor: 3);
		AddL("A favourite on, ammo context 2", 2, 54, () => It(ItemID.WoodenArrow, 40), cursor: 3);
		AddL("A favourite on, carried item in mouse", 0, 36, () => It(ItemID.DirtBlock, 10), () => It(ItemID.StoneBlock, 3), cursor: 3);
		AddL("A favourite on, shift held", 0, 37, () => It(ItemID.DirtBlock, 10), cursor: 3, held: new[] { Keys.LeftShift });
		AddL("A favourite on, new and shiny cleared", 0, 47, () => It(ItemID.DirtBlock, 4, false, 0, true), cursor: 3);
		AddL("A favourite on, pending (nothing changes)", 0, 48, () => It(ItemID.DirtBlock, 4), cursor: 3, pending: true);
		AddL("A favourite, tile entity anchor, shift held (declined: tile)", 0, 49, () => It(ItemID.DirtBlock, 4), cursor: 3, held: new[] { Keys.LeftShift }, tile: true, native: false);
		AddL("A favourite, context 6 (managed only)", 6, 0, () => It(ItemID.DirtBlock, 4), cursor: 3, managed: true);
		return l;
	}

	private static byte[] Snapshot(Player p, ref int stackSplit)
	{
		// 8d2b: the trash row (row 60, trashItem) is compared too.
		// 8d2c: the equipment rows (armour 0..19, dye 0..9, misc equips 0..4) are compared too (the swap bodies write them).
		int n = 59 + 2 + 20 + 10 + 5, size = sizeof(NativeItemRecord);
		byte[] b = new byte[n * size];
		fixed (byte* basePtr = b)
		{
			for (int i = 0; i < 59; i++) ItemRecordBridge.Pack(p.inventory[i], ref *(NativeItemRecord*)(basePtr + i * size));
			ItemRecordBridge.Pack(Main.mouseItem, ref *(NativeItemRecord*)(basePtr + 59 * size));
			ItemRecordBridge.Pack(p.trashItem, ref *(NativeItemRecord*)(basePtr + 60 * size));
			int at = 61;
			for (int i = 0; i < 20; i++, at++) ItemRecordBridge.Pack(p.armor[i], ref *(NativeItemRecord*)(basePtr + at * size));
			for (int i = 0; i < 10; i++, at++) ItemRecordBridge.Pack(p.dye[i], ref *(NativeItemRecord*)(basePtr + at * size));
			for (int i = 0; i < 5; i++, at++) ItemRecordBridge.Pack(p.miscEquips[i], ref *(NativeItemRecord*)(basePtr + at * size));
		}
		stackSplit = Main.stackSplit;
		return b;
	}

	private static string DumpRow(byte[] v, int at)
	{
		var sb = new System.Text.StringBuilder();
		for (int i = 0; i < sizeof(NativeItemRecord) && at + i < v.Length; i++) sb.Append(v[at + i].ToString("x2"));
		return sb.ToString();
	}

	private static void Build(Player p, State s, int seq)
	{
		for (int i = 0; i < 59; i++) p.inventory[i] = new Item();
		// 8d2c: the equipment stacks are 0 (a new Item() has stack 1, which makes HandleOnEquip's full-set checks read
		// Main.Achievements, which is null on the headless server): the same for both arms.
		for (int i = 0; i < p.armor.Length; i++) { p.armor[i] = new Item(); p.armor[i].stack = 0; }
		for (int i = 0; i < p.miscEquips.Length; i++) { p.miscEquips[i] = new Item(); p.miscEquips[i].stack = 0; }
		for (int i = 0; i < p.dye.Length; i++) p.dye[i] = new Item();
		s.Setup(p.inventory, s.Slot);
		Main.mouseItem = s.Mouse();
		Main.stackSplit = s.Split; Main.superFastStack = s.Fast; Main.stackDelay = 7;
		Main.mouseRight = s.Right; Main.mouseRightRelease = s.Release;
		Main.mouseLeft = s.Left; Main.mouseLeftRelease = s.Left && s.Release;
		Main.cursorOverride = s.Cursor;
		Main.keyState = s.Held == null ? default(KeyboardState) : new KeyboardState(s.Held);
		p.itemAnimation = s.Anim;
		p.itemTime = s.Time;
		// 8d2a-4c: the pending state is a fake-cursor item (LocalPlayerHasPendingInventoryActions); the others have none.
		if (s.Pending) FakeCursorItem.Add(ItemID.DirtBlock, 1); else FakeCursorItem.Reset();
		if (s.Tile)
		{
			TileEntity.ByID[TileEntityId] = new BattTileEntity { ID = TileEntityId };
			p.tileEntityAnchor.Set(TileEntityId, 0, 0);
		}
		else p.tileEntityAnchor.Clear();
		// The sell path (cursor 10) reads Main.instance.shop[Main.npcShop]: a harness chest, as vanilla's shop init leaves one.
		if (s.Cursor == 10) Main.instance.shop[Main.npcShop] = Chest.CreateShop();
		// Both arms draw the same random future (bag loot, the managed body's rolls): the same seed for each state, in each arm.
		Main.rand = new UnifiedRandom(7001 + seq);
		// 8d2b: the trash row, the forced shift (ItemSlot.ShiftForcedOn, the gamepad hint's), an open chest.
		p.trashItem = s.Trash();
		ItemSlot.ShiftForcedOn = s.Forced;
		ItemSlot.Options.DisableLeftShiftTrashCan = !s.Alt; // the shift-trash option is off by default on the mouse (vanilla); the choice states turn it on
		p.chest = s.Chest ? 0 : -1; // every state sets it (the chest state must not leak into the next one)
		// The alternate click's choice: vanilla's GetAlternateClickAction for this state (what OverrideHover puts in cursorOverride).
		if (s.Alt)
		{
			ItemSlot.AlternateClickAction? act = ItemSlot.GetAlternateClickAction(p.inventory, s.Context, s.Slot);
			Main.cursorOverride = act.HasValue ? act.Value.cursorOverride : 0;
		}
		s.Resolved = Main.cursorOverride;
	}

	// ---- Plan 70 8d2d, kind F: the hide-icon clicks (entry 901). Each state is run twice on the census player: the vanilla
	// branch (HideIconManaged, which runs the extracted Main.DrawInventory blocks; plan 70 8d2d2) and the wrapper (PlayerBridge.RunSlotHide,
	// native entry 901, the managed flip as CALL 866 op 7). The hide bits, the super cart, the buffs and the client's
	// mouseLeftRelease are compared after each arm. Sounds are not captured (the SoundEngine has no hook here).
	private sealed class HideState
	{
		internal string Name; internal int Toggle, Slot; internal bool Left = true, Release = true, Air = true, OnIcon = true;
		internal bool Unlocked, Enabled; internal bool[] Hide = new bool[10]; internal bool[] Misc = new bool[5];
		internal int PetBuff, LightBuff; internal int[] Buffs = new int[0]; // pairs: index, type
		internal bool ExpectNative = true;
	}

	/// The vanilla branch of one hide click, now the extracted Main.DrawInventory blocks (`tools/rewriter --mode inventory-hide-extract`,
	/// plan 70 8d2d2): InventoryHideMiscClickCSharp, InventoryHideCartClickCSharp and InventoryHideAccessoryClickCSharp, run by
	/// reflection. What DrawInventory keeps around them is transcribed here: the misc gate `num25 != -1 && mouseItem.IsAir`, the
	/// cart gate `flag2 && mouseItem.IsAir` (flag2 = unlockedSuperCart), and the loop range 0..9 of the accessories. The icon
	/// geometry is the harness's: an icon rectangle, and the mouse point inside it (onIcon) or outside it.
	private static readonly MethodInfo VanillaMisc = typeof(Main).GetMethod("InventoryHideMiscClickCSharp", BindingFlags.NonPublic | BindingFlags.Static);
	private static readonly MethodInfo VanillaCart = typeof(Main).GetMethod("InventoryHideCartClickCSharp", BindingFlags.NonPublic | BindingFlags.Static);
	private static readonly MethodInfo VanillaAcc = typeof(Main).GetMethod("InventoryHideAccessoryClickCSharp", BindingFlags.NonPublic | BindingFlags.Static);

	private static void HideIconManaged(Player p, int toggle, int slot, bool mouseLeft, bool release, bool air, bool onIcon)
	{
		var icon = new Microsoft.Xna.Framework.Rectangle(500, 300, 26, 26);
		var at = onIcon ? new Microsoft.Xna.Framework.Point(510, 310) : new Microsoft.Xna.Framework.Point(0, 0);
		switch (toggle)
		{
			case SlotCall.HideMisc:
				// DrawInventory: if (num25 != -1 && mouseItem.IsAir) { ... if (r2.Contains(value) ...) <block> }; num25 is 0 or 1 for the icons.
				if (!air || !(slot == 0 || slot == 1)) return;
				VanillaMisc.Invoke(null, new object[] { slot, icon, at, false, 0 });
				return;
			case SlotCall.HideCart:
				// DrawInventory: if (flag2 && mouseItem.IsAir) { ... if (r2.Contains(value) ...) <block> }; flag2 = unlockedSuperCart.
				if (!air || !p.unlockedSuperCart) return;
				VanillaCart.Invoke(null, new object[] { icon, at, false, 0 });
				return;
			default:
				// DrawInventory: for num40 in 0..9 (the icons are 3..9; the if's own condition declines 0..2).
				if (slot < 0 || slot > 9) return;
				var rect = new Microsoft.Xna.Framework.Rectangle(800, 400 + 56 * slot, 26, 26);
				int savedX = Main.mouseX, savedY = Main.mouseY;
				Main.mouseX = onIcon ? rect.X + 13 : 0; Main.mouseY = onIcon ? rect.Y + 13 : 0;
				try { VanillaAcc.Invoke(null, new object[] { slot, rect, 0 }); }
				finally { Main.mouseX = savedX; Main.mouseY = savedY; }
				return;
		}
	}

	private static string HideSig(Player p)
	{
		var sb = new System.Text.StringBuilder();
		sb.Append("acc:");
		for (int k = 0; k < 10; k++) sb.Append(p.hideVisibleAccessory[k] ? '1' : '0');
		sb.Append(" misc:");
		for (int k = 0; k < 5; k++) sb.Append(p.hideMisc[k] ? '1' : '0');
		sb.Append(" cart:").Append(p.unlockedSuperCart ? 'u' : '-').Append(p.enabledSuperCart ? 'e' : '-');
		sb.Append(" lr:").Append(Main.mouseLeftRelease ? 1 : 0);
		sb.Append(" buffs:");
		for (int k = 0; k < p.buffType.Length; k++) if (p.buffType[k] != 0 || p.buffTime[k] != 0) sb.Append(k).Append('=').Append(p.buffType[k]).Append('/').Append(p.buffTime[k]).Append(' ');
		return sb.ToString();
	}

	private static List<HideState> HideStates()
	{
		var l = new List<HideState>();
		void Add(string n, int toggle, int slot, Action<HideState> f = null, bool left = true, bool release = true, bool air = true, bool onIcon = true, bool native = true)
		{
			var s = new HideState { Name = n, Toggle = toggle, Slot = slot, Left = left, Release = release, Air = air, OnIcon = onIcon, ExpectNative = native, PetBuff = 60, LightBuff = 27 };
			f?.Invoke(s);
			l.Add(s);
		}
		Add("H accessory 3 shown -> hidden", SlotCall.HideAccessory, 3);
		Add("H accessory 5 hidden -> shown", SlotCall.HideAccessory, 5, s => s.Hide[5] = true);
		Add("H accessory 9 hidden -> shown", SlotCall.HideAccessory, 9, s => s.Hide[9] = true);
		Add("H accessory 4 hidden, other slots hidden too", SlotCall.HideAccessory, 4, s => { s.Hide[4] = true; s.Hide[6] = true; });
		Add("H accessory 3, button held (no release)", SlotCall.HideAccessory, 3, release: false);
		Add("H accessory 3, carried item in the mouse", SlotCall.HideAccessory, 3, air: false);
		Add("H accessory 3, cursor off the icon", SlotCall.HideAccessory, 3, onIcon: false);
		Add("H accessory 2 (declined: no icon)", SlotCall.HideAccessory, 2, native: false);
		Add("H accessory 10 (declined: out of range)", SlotCall.HideAccessory, 10, native: false);
		Add("H pet shown -> hidden, buff 60 cleared", SlotCall.HideMisc, 0, s => s.Buffs = new[] { 3, 60, 4, 40 });
		Add("H pet hidden -> shown (no clear)", SlotCall.HideMisc, 0, s => { s.Misc[0] = true; s.Buffs = new[] { 3, 60 }; });
		Add("H pet shown -> hidden, buff absent", SlotCall.HideMisc, 0, s => s.Buffs = new[] { 4, 40 });
		Add("H light shown -> hidden, buff 27 clears 27, 102, 101", SlotCall.HideMisc, 1, s => s.Buffs = new[] { 4, 27, 5, 102, 6, 101, 7, 40 });
		Add("H light shown -> hidden, buff 40 clears 40 only", SlotCall.HideMisc, 1, s => { s.LightBuff = 40; s.Buffs = new[] { 4, 40, 5, 102 }; });
		Add("H light hidden -> shown (no clear)", SlotCall.HideMisc, 1, s => { s.Misc[1] = true; s.Buffs = new[] { 4, 27 }; });
		Add("H light, button held (no release)", SlotCall.HideMisc, 1, release: false);
		Add("H light, carried item in the mouse", SlotCall.HideMisc, 1, air: false);
		Add("H misc slot 2 (declined: no icon)", SlotCall.HideMisc, 2, native: false);
		Add("H cart unlocked, enabled -> disabled", SlotCall.HideCart, 0, s => { s.Unlocked = true; s.Enabled = true; });
		Add("H cart unlocked, disabled -> enabled", SlotCall.HideCart, 0, s => { s.Unlocked = true; s.Enabled = false; });
		Add("H cart locked (declined: no icon)", SlotCall.HideCart, 0, s => { s.Unlocked = false; s.Enabled = true; }, native: false);
		Add("H cart unlocked, carried item (no-op)", SlotCall.HideCart, 0, s => { s.Unlocked = true; s.Enabled = true; }, air: false);
		Add("H cart unlocked, button held (no-op)", SlotCall.HideCart, 0, s => { s.Unlocked = true; s.Enabled = false; }, release: false);
		return l;
	}

	private static void BuildHide(Player p, HideState s, int seq)
	{
		for (int k = 0; k < 10; k++) p.hideVisibleAccessory[k] = s.Hide[k];
		for (int k = 0; k < 5; k++) p.hideMisc[k] = s.Misc[k];
		p.unlockedSuperCart = s.Unlocked;
		p.enabledSuperCart = s.Enabled;
		p.miscEquips[0] = new Item(); p.miscEquips[0].buffType = s.PetBuff;
		p.miscEquips[1] = new Item(); p.miscEquips[1].buffType = s.LightBuff;
		Array.Clear(p.buffType, 0, p.buffType.Length);
		Array.Clear(p.buffTime, 0, p.buffTime.Length);
		for (int k = 0; k + 1 < s.Buffs.Length; k += 2) { p.buffType[s.Buffs[k]] = s.Buffs[k + 1]; p.buffTime[s.Buffs[k]] = 600; }
		Main.mouseItem = s.Air ? new Item() : It(ItemID.DirtBlock, 1);
		Main.mouseLeft = s.Left;
		Main.mouseLeftRelease = s.Release;
		Main.rand = new UnifiedRandom(7101 + seq);
	}

	private static void RunHide(Player p)
	{
		bool[] savedHide = (bool[])p.hideVisibleAccessory.Clone();
		bool[] savedMisc = new bool[5];
		for (int k = 0; k < 5; k++) savedMisc[k] = p.hideMisc[k];
		int[] savedType = (int[])p.buffType.Clone(), savedTime = (int[])p.buffTime.Clone();
		Item savedPet = p.miscEquips[0], savedLight = p.miscEquips[1], savedMouse = Main.mouseItem;
		bool savedUnlocked = p.unlockedSuperCart, savedEnabled = p.enabledSuperCart, savedL = Main.mouseLeft, savedLR = Main.mouseLeftRelease;
		UnifiedRandom savedRand = Main.rand;
		int savedMyPlayer = Main.myPlayer;
		// The extracted vanilla bodies read player[myPlayer]: the census player is the local player here (the caller restored myPlayer).
		if (!ReferenceEquals(Main.player[p.whoAmI], p)) { Console.WriteLine("[SLOT-BATTERY-HIDE] census player is not Main.player[whoAmI]; not run"); return; }
		Main.myPlayer = p.whoAmI;
		int states = 0, native = 0, declined = 0, failed = 0, mismatches = 0;
		try
		{
			foreach (HideState s in HideStates())
			{
				states++;
				BuildHide(p, s, states);
				HideIconManaged(p, s.Toggle, s.Slot, s.Left, s.Release, s.Air, s.OnIcon);
				string a = HideSig(p);
				BuildHide(p, s, states);
				long n0 = PlayerBridge.NativeCalls(PlayerEntry.SlotHide), d0 = PlayerBridge.DeclinedCalls(PlayerEntry.SlotHide), f0 = PlayerBridge.Failures(PlayerEntry.SlotHide);
				PlayerBridge.RunSlotHide(p, s.Toggle, s.Slot, s.Left, s.Release, s.Air, s.OnIcon, () => HideIconManaged(p, s.Toggle, s.Slot, s.Left, s.Release, s.Air, s.OnIcon));
				long dn = PlayerBridge.NativeCalls(PlayerEntry.SlotHide) - n0, dd = PlayerBridge.DeclinedCalls(PlayerEntry.SlotHide) - d0, df = PlayerBridge.Failures(PlayerEntry.SlotHide) - f0;
				string b = HideSig(p);
				native += (int)dn; declined += (int)dd; failed += (int)df;
				string where = null;
				if (a != b) where = "managed [" + a + "] native [" + b + "]";
				if (df != 0) where = (where ?? "") + " (native failed)";
				if (s.ExpectNative && dn != 1) where = (where ?? "") + " (expected native, native " + dn + " declined " + dd + ")";
				if (!s.ExpectNative && dd != 1) where = (where ?? "") + " (expected decline, native " + dn + " declined " + dd + ")";
				if (where != null) { mismatches++; Console.WriteLine("[SLOT-BATTERY-HIDE] MISMATCH " + s.Name + ": " + where); }
			}
		}
		finally
		{
			for (int k = 0; k < 10; k++) p.hideVisibleAccessory[k] = savedHide[k];
			for (int k = 0; k < 5; k++) p.hideMisc[k] = savedMisc[k];
			for (int k = 0; k < savedType.Length; k++) { p.buffType[k] = savedType[k]; p.buffTime[k] = savedTime[k]; }
			p.miscEquips[0] = savedPet; p.miscEquips[1] = savedLight;
			p.unlockedSuperCart = savedUnlocked; p.enabledSuperCart = savedEnabled;
			Main.mouseItem = savedMouse; Main.mouseLeft = savedL; Main.mouseLeftRelease = savedLR; Main.rand = savedRand; Main.myPlayer = savedMyPlayer;
		}
		Console.WriteLine("[SLOT-BATTERY-HIDE] states " + states + ", native " + native + ", declined " + declined + ", failed " + failed + ", mismatches " + mismatches);
	}

	internal static void Run(Player p)
	{
		MethodInfo managedRight = typeof(ItemSlot).GetMethod("RightClickCSharp", BindingFlags.NonPublic | BindingFlags.Static);
		MethodInfo managedLeft = typeof(ItemSlot).GetMethod("LeftClickCSharp", BindingFlags.NonPublic | BindingFlags.Static);
		Item[] savedArmor = (Item[])p.armor.Clone(), savedDye = (Item[])p.dye.Clone();
		Item[] savedInv = new Item[59];
		for (int i = 0; i < 59; i++) savedInv[i] = p.inventory[i];
		Item savedMouse = Main.mouseItem;
		int savedMy = Main.myPlayer, savedAnim = p.itemAnimation, savedSplit = Main.stackSplit, savedFast = Main.superFastStack, savedDelay = Main.stackDelay;
		bool savedR = Main.mouseRight, savedRR = Main.mouseRightRelease, savedL = Main.mouseLeft, savedLR = Main.mouseLeftRelease;
		int savedCursor = Main.cursorOverride, savedTime = p.itemTime;
		KeyboardState savedKeys = Main.keyState;
		PlayerInteractionAnchor savedAnchor = p.tileEntityAnchor;
		Chest savedShop = Main.instance.shop[Main.npcShop];
		UnifiedRandom savedRand = Main.rand;
		Item savedTrash = p.trashItem;
		int savedChest = p.chest;
		int states = 0, native = 0, declined = 0, managedOnly = 0, mismatches = 0, failed = 0, effectMismatches = 0, effectsCompared = 0;
		Main.myPlayer = p.whoAmI;
		ItemSlot.OnItemTransferred += OnTransfer;
		AchievementsHelper.OnItemPickup += OnPickup;
		try
		{
			foreach (State s in States())
			{
				states++;
				Build(p, s, states);
				// The managed arm: vanilla's body, with the effects it raises recorded in order.
				_fx = new List<string>();
				(s.Left ? managedLeft : managedRight).Invoke(null, new object[] { p.inventory, s.Context, s.Slot });
				List<string> fxA = _fx;
				int splitA = 0, splitB = 0;
				byte[] a = Snapshot(p, ref splitA);
				Build(p, s, states);
				// 8d2b: a release with cursor 6 is the alternate click's trash (entry 898); every other left click is entry 897.
				// A managed-only state (context not 0 or 2) is counted on 897: the eligibility check runs before the routing.
				int entry = !s.Left ? (s.Equip ? PlayerEntry.SlotEquip : PlayerEntry.SlotRight) : s.Managed ? PlayerEntry.SlotLeft : (s.Release && Main.mouseLeftRelease && s.Resolved == 6) ? PlayerEntry.SlotAlt : (s.Release && Main.mouseLeftRelease && s.Resolved == 3) ? PlayerEntry.SlotToggle : PlayerEntry.SlotLeft;
				long n0 = PlayerBridge.NativeCalls(entry), d0 = PlayerBridge.DeclinedCalls(entry), f0 = PlayerBridge.Failures(entry), m0 = PlayerBridge.ManagedCalls(entry);
				_fx = new List<string>();
				if (s.Left) ItemSlot.LeftClick(p.inventory, s.Context, s.Slot); else ItemSlot.RightClick(p.inventory, s.Context, s.Slot);
				List<string> fxB = _fx;
				long dn = PlayerBridge.NativeCalls(entry) - n0, dd = PlayerBridge.DeclinedCalls(entry) - d0, df = PlayerBridge.Failures(entry) - f0, dm = PlayerBridge.ManagedCalls(entry) - m0;
				byte[] b = Snapshot(p, ref splitB);
				native += (int)dn; declined += (int)dd; failed += (int)df; managedOnly += (int)(s.Managed ? dm : 0);
				string where = null;
				// A declined state runs the managed body both times (TryOpenContainer draws random loot, SwapEquip moves equipment):
				// only the decline is checked. A managed-only state (the wrapper does not admit its context) is only counted.
				if (s.Managed) { if (dn != 0 || dd != 0 || dm != 1) where = "managed-only: native " + dn + " declined " + dd + " managed " + dm; }
				else if (!s.ExpectNative) { }
				else if (splitA != splitB) where = "stackSplit " + splitA + " vs " + splitB;
				else
				{
					int size = sizeof(NativeItemRecord);
					for (int k = 0; k < a.Length && where == null; k++) if (a[k] != b[k]) where = (k / size == 59 ? "carried item" : k / size == 60 ? "trash row" : k / size > 60 ? "equip row " + (k / size - 61) : "row " + (k / size)) + " byte " + (k % size) + " managed " + a[k] + " native " + b[k] + " (row record: " + DumpRow(a, k / size * size) + " | " + DumpRow(b, k / size * size) + ")";
				}
				if (df != 0) where = (where ?? "") + " (native failed)";
				if (!s.Managed && s.ExpectNative && dn != 1) where = (where ?? "") + " (expected native, native " + dn + " declined " + dd + ")";
				if (!s.Managed && !s.ExpectNative && dd != 1) where = (where ?? "") + " (expected decline, native " + dn + " declined " + dd + ")";
				if (where != null) { mismatches++; Console.WriteLine("[SLOT-BATTERY] MISMATCH " + s.Name + ": " + where + " | cursor " + s.Resolved + " entry " + entry + " managed fx [" + string.Join("; ", fxA) + "] native fx [" + string.Join("; ", fxB) + "]"); }
				// The effects, in order, of both arms (the same states, the same events). Compared for every state.
				effectsCompared += fxA.Count;
				bool fxSame = fxA.Count == fxB.Count;
				for (int k = 0; fxSame && k < fxA.Count; k++) fxSame = fxA[k] == fxB[k];
				if (!fxSame)
				{
					effectMismatches++;
					Console.WriteLine("[SLOT-BATTERY] EFFECT MISMATCH " + s.Name + ": managed [" + string.Join("; ", fxA) + "] native [" + string.Join("; ", fxB) + "]");
				}
			}
		}
		finally
		{
			ItemSlot.OnItemTransferred -= OnTransfer;
			AchievementsHelper.OnItemPickup -= OnPickup;
			TileEntity.ByID.Remove(TileEntityId);
			FakeCursorItem.Reset();
			ItemSlot.ShiftForcedOn = false;
			ItemSlot.Options.DisableLeftShiftTrashCan = true;
			p.trashItem = savedTrash;
			p.chest = savedChest;
			p.tileEntityAnchor = savedAnchor;
			Main.rand = savedRand;
			Main.instance.shop[Main.npcShop] = savedShop;
			for (int i = 0; i < 59; i++) p.inventory[i] = savedInv[i];
			for (int i = 0; i < savedArmor.Length; i++) p.armor[i] = savedArmor[i];
			for (int i = 0; i < savedDye.Length; i++) p.dye[i] = savedDye[i];
			Main.mouseItem = savedMouse; Main.myPlayer = savedMy; p.itemAnimation = savedAnim; p.itemTime = savedTime;
			Main.stackSplit = savedSplit; Main.superFastStack = savedFast; Main.stackDelay = savedDelay; Main.mouseRight = savedR; Main.mouseRightRelease = savedRR;
			Main.mouseLeft = savedL; Main.mouseLeftRelease = savedLR; Main.cursorOverride = savedCursor; Main.keyState = savedKeys;
		}
		RunHide(p);
		// SLOT_CHEST_BATTERY=0 skips the container battery (plan 70 8d2e part D: the managed count check).
		if (PortDiagEnv.Get("SLOT_CHEST_BATTERY") != "0") RunContainer(p);
		// Plan 70 8d2e B7: the QuickMana void-bag battery (under the same switch: it adds no managed entry count).
		if (PortDiagEnv.Get("SLOT_CHEST_BATTERY") != "0") QuickManaBattery.Run(p);
		// Plan 70 8d2e E-a: the chest button battery (kind G, entry 902); its own switch CHEST_BUTTON_BATTERY=0.
		ChestButtonBattery.Run(p);
		// Plan 70 8d4c: the inventory sort battery (command kind 9, entry 903); off unless INV_SORT_BATTERY=1 (default off, not run in 8d4c).
		if (PortDiagEnv.Get("INV_SORT_BATTERY") == "1") InventorySortBattery.Run(p);
		Console.WriteLine("[SLOT-BATTERY] states " + states + ", native " + native + ", declined " + declined + ", managed-only " + managedOnly + ", failed " + failed + ", mismatches " + mismatches + ", effect mismatches " + effectMismatches + ", effects compared " + effectsCompared);
	}

	// ---- Plan 70 8d2e part D: the open container's clicks (contexts 3, 4, 32; entries 896 and 897 on the store's rows) ----
	// Each state runs twice on the census player with the container open: the managed ItemSlot.RightClickCSharp or LeftClickCSharp
	// on the container's managed array (the vanilla arm), then the wrapper (native when it admits the state; the store's rows are
	// the native side). Compared after each arm: the owner's rows (Snapshot), every container row (presence and each ItemRecord
	// byte), Main.stackSplit and the effects (AnnounceTransfer). Expect: 'N' the entry runs natively, 'D' the entry declines
	// before any write (the managed body runs), 'M' the wrapper does not admit the state (the array is not the open container).
	// Not captured: sounds and the coin slot (no hook), the client's message 32 (netMode 1 is declined by the wrapper).
	private sealed class CState
	{
		internal string Name; internal int Context, Chest, Slot; internal bool Left, Release = true, Foreign;
		internal int Split, Fast, Cursor, Anim; internal Func<Item> Mouse = () => new Item(); internal char Expect = 'N';
		internal bool Pending; internal Action<Item[]> Rows;
	}

	private static readonly int[] ContainerContexts = { 3, 4, 32 };

	private static State AsState(CState s) => new State
	{
		Name = s.Name, Context = s.Context, Slot = s.Slot, Setup = (a, sl) => { }, Mouse = s.Mouse, Split = s.Split, Fast = s.Fast,
		Anim = s.Anim, Right = !s.Left, Release = s.Release, Left = s.Left, Cursor = s.Cursor, Pending = s.Pending,
	};

	/// The rows every container state starts from: wood, dirt (a stack of 5, a favourite of 1, a full stack of 999), iron bars,
	/// coins (10 and 30), a copper helmet (equippable, stack 1) and a shiny wood.
	private static void BaseRows(Item[] arr)
	{
		arr[0] = It(ItemID.Wood, 20);
		arr[1] = It(ItemID.DirtBlock, 5);
		arr[2] = It(ItemID.DirtBlock, 1, fav: true);
		arr[3] = It(ItemID.IronBar, 7);
		arr[4] = It(ItemID.CopperCoin, 10);
		arr[5] = It(ItemID.DirtBlock, 999);
		arr[8] = It(ItemID.CopperCoin, 30);
		arr[9] = It(ItemID.CopperHelmet, 1);
		arr[10] = It(ItemID.Wood, 1, shiny: true);
	}

	private static Item[] ContainerArray(Player p, int chest)
	{
		if (chest >= 0) return Main.chest[chest].item;
		return p.GetCurrentContainer().item;
	}

	/// The owner, the mouse and the flags (Build), then the open container (`chest`: a world chest, or -2..-5 for a bank) with the
	/// base rows and the state's rows, flushed to the store before a native arm. A foreign state runs on the owner's inventory.
	private static Item[] BuildContainer(Player p, CState s, int seq)
	{
		Build(p, AsState(s), seq);
		p.chest = s.Chest;
		Item[] arr = s.Foreign ? p.inventory : ContainerArray(p, s.Chest);
		if (!s.Foreign)
		{
			// Every row is cleared first: a managed arm's writes must not survive into the next arm's rebuild.
			for (int i = 0; i < arr.Length; i++) arr[i] = new Item();
			BaseRows(arr);
			s.Rows?.Invoke(arr);
		}
		ChestBridge.BeforeNative();
		return arr;
	}

	private static unsafe byte[] RowsBytes(Item[] arr)
	{
		int size = sizeof(NativeItemRecord), stride = size + 1;
		byte[] v = new byte[arr.Length * stride];
		fixed (byte* basePtr = v)
		{
			for (int i = 0; i < arr.Length; i++)
			{
				if (arr[i] == null) continue;
				v[i * stride] = 1;
				ItemRecordBridge.Pack(arr[i], ref *(NativeItemRecord*)(basePtr + i * stride + 1));
			}
		}
		return v;
	}

	private static string FirstRowDiff(byte[] a, byte[] b, int stride)
	{
		if (a.Length != b.Length) return "container length " + (a.Length / stride) + " vs " + (b.Length / stride);
		for (int k = 0; k < a.Length; k++)
		{
			if (a[k] == b[k]) continue;
			int off = k % stride;
			return "container row " + (k / stride) + (off == 0 ? " presence" : " byte " + (off - 1)) + " managed " + a[k] + " native " + b[k];
		}
		return null;
	}

	private static List<CState> ContainerStates(int worldChest, int ctx)
	{
		int chest = ctx == 3 ? worldChest : ctx == 4 ? -2 : -5;
		var l = new List<CState>();
		void L(string n, int slot, Func<Item> mouse = null, char expect = 'N', int cursor = 0, bool release = true, int anim = 0, bool pending = false, Action<Item[]> rows = null, bool foreign = false)
			=> l.Add(new CState { Name = "ctx " + ctx + " left: " + n, Context = ctx, Chest = chest, Slot = slot, Left = true, Mouse = mouse ?? (() => new Item()), Expect = expect, Cursor = cursor, Release = release, Anim = anim, Pending = pending, Rows = rows, Foreign = foreign });
		void R(string n, int slot, Func<Item> mouse = null, char expect = 'N', int split = 0, int fast = 0, bool release = true, int anim = 0, bool pending = false, Action<Item[]> rows = null)
			=> l.Add(new CState { Name = "ctx " + ctx + " right: " + n, Context = ctx, Chest = chest, Slot = slot, Left = false, Mouse = mouse ?? (() => new Item()), Expect = expect, Split = split, Fast = fast, Release = release, Anim = anim, Pending = pending, Rows = rows });
		Func<Item> dirt5 = () => It(ItemID.DirtBlock, 5);
		L("empty cursor, stack 20 picked", 0);
		L("empty cursor, favourite 1 picked", 2);
		L("carried dirt 5 into an empty slot", 6, dirt5);
		L("carried dirt 5 merges into dirt 5", 1, dirt5);
		L("carried dirt 5 onto a full dirt 999 (swap)", 5, dirt5);
		L("carried iron 7 swaps with dirt 5", 1, () => It(ItemID.IronBar, 7));
		L("carried favourite dirt 1 into an empty slot", 6, () => It(ItemID.DirtBlock, 1, fav: true));
		L("carried coins 10 into an empty slot", 6, () => It(ItemID.CopperCoin, 10));
		L("carried coins 10 merge into coins 30", 8, () => It(ItemID.CopperCoin, 10));
		L("carried dirt 20 overflows dirt 990", 7, () => It(ItemID.DirtBlock, 20), rows: a => a[7] = It(ItemID.DirtBlock, 990));
		L("no release (press only), carried dirt 5", 1, dirt5, release: false);
		L("pending inventory action", 1, dirt5, pending: true);
		L("bank rule: favourite 3213 (piggy)", 6, () => It(3213, 1, fav: true), expect: ctx == 4 && chest == -2 ? 'D' : 'N');
		L("bank rule: favourite 4131 (void vault item)", 6, () => It(4131, 1, fav: true), expect: ctx == 32 && chest == -5 ? 'D' : 'N');
		L("shift out of the chest (cursor 8)", 0, cursor: 8, expect: 'D');
		L("shift into the chest (cursor 9)", 6, dirt5, cursor: 9, expect: 'D');
		L("trash (cursor 6) on a chest slot", 0, cursor: 6, expect: 'D');
		L("favourite (cursor 3) on a chest slot", 0, cursor: 3, expect: 'D');
		L("foreign array (the owner's inventory) in this context", 0, foreign: true, expect: 'M');
		R("empty cursor, one of 20 picked", 0);
		R("empty cursor, super fast 2", 0, fast: 2);
		R("carried dirt 5 gains one", 1, dirt5);
		R("stackSplit 5 (no pick)", 0, split: 5);
		R("favourite stack 1 picked", 2);
		R("coins 10 picked", 4);
		R("equippable stack 1, release (SwapEquip: declined)", 9, expect: 'D');
		R("different type, not stackable (no pick)", 3, dirt5);
		R("carried full dirt 999 (no pick)", 5, () => It(ItemID.DirtBlock, 999));
		return l;
	}

	internal static void RunContainer(Player p)
	{
		if (!ChestBridge.On) { Console.WriteLine("[CHEST-BATTERY] off: the chest store is off"); return; }
		int worldIndex = -1;
		for (int i = 0; i < Main.chest.Length && worldIndex < 0; i++)
			if (Main.chest[i] != null && Main.chest[i].item != null && Main.chest[i].item.Length >= 40) worldIndex = i;
		if (worldIndex < 0) { Console.WriteLine("[CHEST-BATTERY] no world chest with 40 rows: not run"); return; }
		MethodInfo managedRight = typeof(ItemSlot).GetMethod("RightClickCSharp", BindingFlags.NonPublic | BindingFlags.Static);
		MethodInfo managedLeft = typeof(ItemSlot).GetMethod("LeftClickCSharp", BindingFlags.NonPublic | BindingFlags.Static);
		Item[] savedWorld = (Item[])Main.chest[worldIndex].item.Clone();
		Item[] savedBank = (Item[])p.bank.item.Clone(), savedBank2 = (Item[])p.bank2.item.Clone(), savedBank3 = (Item[])p.bank3.item.Clone(), savedBank4 = (Item[])p.bank4.item.Clone();
		Item[] savedInv = new Item[59];
		for (int i = 0; i < 59; i++) savedInv[i] = p.inventory[i];
		Item savedMouse = Main.mouseItem;
		int savedChest = p.chest, savedMy = Main.myPlayer, savedSplit = Main.stackSplit, savedFast = Main.superFastStack, savedDelay = Main.stackDelay;
		bool savedR = Main.mouseRight, savedRR = Main.mouseRightRelease, savedL = Main.mouseLeft, savedLR = Main.mouseLeftRelease;
		int savedCursor = Main.cursorOverride, savedAnim = p.itemAnimation, savedTime = p.itemTime;
		KeyboardState savedKeys = Main.keyState;
		UnifiedRandom savedRand = Main.rand;
		Main.myPlayer = p.whoAmI;
		var states = new int[3]; var native = new int[3]; var declined = new int[3]; var managedOnly = new int[3];
		var failed = new int[3]; var mismatches = new int[3]; var effMismatches = new int[3]; var fxCompared = new int[3];
		int seq = 0;
		ItemSlot.OnItemTransferred += OnTransfer;
		AchievementsHelper.OnItemPickup += OnPickup;
		try
		{
			foreach (int ctx in ContainerContexts)
			{
				int ci = ctx == 3 ? 0 : ctx == 4 ? 1 : 2;
				foreach (CState s in ContainerStates(worldIndex, ctx))
				{
					seq++;
					states[ci]++;
					Item[] arr = BuildContainer(p, s, seq);
					Item[] inv = s.Foreign ? p.inventory : arr;
					_fx = new List<string>();
					(s.Left ? managedLeft : managedRight).Invoke(null, new object[] { inv, s.Context, s.Slot });
					List<string> fxA = _fx;
					int splitA = 0, splitB = 0;
					byte[] a = Snapshot(p, ref splitA);
					byte[] ca = s.Foreign ? new byte[0] : RowsBytes(ContainerArray(p, s.Chest));
					// The second arm: the same state, rebuilt, then the wrapper.
					arr = BuildContainer(p, s, seq);
					inv = s.Foreign ? p.inventory : arr;
					int entry = s.Left ? PlayerEntry.SlotLeft : PlayerEntry.SlotRight;
					long n0 = PlayerBridge.NativeCalls(entry), d0 = PlayerBridge.DeclinedCalls(entry), f0 = PlayerBridge.Failures(entry), m0 = PlayerBridge.ManagedCalls(entry);
					_fx = new List<string>();
					if (s.Left) ItemSlot.LeftClick(inv, s.Context, s.Slot); else ItemSlot.RightClick(inv, s.Context, s.Slot);
					List<string> fxB = _fx;
					long dn = PlayerBridge.NativeCalls(entry) - n0, dd = PlayerBridge.DeclinedCalls(entry) - d0, df = PlayerBridge.Failures(entry) - f0, dm = PlayerBridge.ManagedCalls(entry) - m0;
					byte[] b = Snapshot(p, ref splitB);
					byte[] cb = s.Foreign ? new byte[0] : RowsBytes(ContainerArray(p, s.Chest));
					native[ci] += (int)dn; declined[ci] += (int)dd; failed[ci] += (int)df; if (dn == 0 && dd == 0 && dm == 1) managedOnly[ci]++;
					string where = null;
					if (df != 0) where = "native failed";
					else if (s.Expect == 'N' && !(dn == 1 && dd == 0)) where = "expected native, native " + dn + " declined " + dd + " managed " + dm;
					else if (s.Expect == 'D' && !(dn == 0 && dd == 1)) where = "expected decline, native " + dn + " declined " + dd + " managed " + dm;
					else if (s.Expect == 'M' && !(dn == 0 && dd == 0 && dm == 1)) where = "expected managed-only, native " + dn + " declined " + dd + " managed " + dm;
					if (where == null && splitA != splitB) where = "stackSplit " + splitA + " vs " + splitB;
					if (where == null)
					{
						int size = sizeof(NativeItemRecord);
						for (int k = 0; k < a.Length && where == null; k++)
							if (a[k] != b[k]) where = (k / size == 59 ? "carried item" : k / size == 60 ? "trash row" : k / size > 60 ? "equip row " + (k / size - 61) : "row " + (k / size)) + " byte " + (k % size) + " managed " + a[k] + " native " + b[k];
						if (where == null) where = FirstRowDiff(ca, cb, size + 1);
					}
					if (where != null) { mismatches[ci]++; Console.WriteLine("[CHEST-BATTERY] MISMATCH " + s.Name + ": " + where); }
					fxCompared[ci] += fxA.Count;
					bool fxSame = fxA.Count == fxB.Count;
					for (int k = 0; fxSame && k < fxA.Count; k++) fxSame = fxA[k] == fxB[k];
					if (!fxSame) { effMismatches[ci]++; Console.WriteLine("[CHEST-BATTERY] EFFECT MISMATCH " + s.Name + ": managed [" + string.Join("; ", fxA) + "] native [" + string.Join("; ", fxB) + "]"); }
				}
			}
		}
		finally
		{
			ItemSlot.OnItemTransferred -= OnTransfer;
			AchievementsHelper.OnItemPickup -= OnPickup;
			FakeCursorItem.Reset();
			Item[] wa = Main.chest[worldIndex].item;
			for (int i = 0; i < wa.Length; i++) wa[i] = savedWorld[i];
			Item[][] banks = { p.bank.item, p.bank2.item, p.bank3.item, p.bank4.item };
			Item[][] saved = { savedBank, savedBank2, savedBank3, savedBank4 };
			for (int k = 0; k < 4; k++) for (int i = 0; i < banks[k].Length; i++) banks[k][i] = saved[k][i];
			for (int i = 0; i < 59; i++) p.inventory[i] = savedInv[i];
			p.chest = savedChest;
			ChestBridge.BeforeNative();
			Main.mouseItem = savedMouse; Main.myPlayer = savedMy; p.itemAnimation = savedAnim; p.itemTime = savedTime;
			Main.stackSplit = savedSplit; Main.superFastStack = savedFast; Main.stackDelay = savedDelay; Main.mouseRight = savedR; Main.mouseRightRelease = savedRR;
			Main.mouseLeft = savedL; Main.mouseLeftRelease = savedLR; Main.cursorOverride = savedCursor; Main.keyState = savedKeys; Main.rand = savedRand;
		}
		int t0 = 0, t1 = 0, t2 = 0, t3 = 0, t4 = 0, t5 = 0, t6 = 0, t7 = 0;
		for (int ci = 0; ci < 3; ci++)
		{
			Console.WriteLine("[CHEST-BATTERY] context " + ContainerContexts[ci] + " states " + states[ci] + ", native " + native[ci] + ", declined " + declined[ci] + ", managed-only " + managedOnly[ci] + ", failed " + failed[ci] + ", mismatches " + mismatches[ci] + ", effect mismatches " + effMismatches[ci] + ", effects compared " + fxCompared[ci]);
			t0 += states[ci]; t1 += native[ci]; t2 += declined[ci]; t3 += managedOnly[ci]; t4 += failed[ci]; t5 += mismatches[ci]; t6 += effMismatches[ci]; t7 += fxCompared[ci];
		}
		Console.WriteLine("[CHEST-BATTERY] states " + t0 + ", native " + t1 + ", declined " + t2 + ", managed-only " + t3 + ", failed " + t4 + ", mismatches " + t5 + ", effect mismatches " + t6 + ", effects compared " + t7);
	}
}
