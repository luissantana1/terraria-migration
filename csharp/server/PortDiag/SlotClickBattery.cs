using System;
using System.Collections.Generic;
using System.Reflection;
using Terraria.ID;
using Terraria.UI;

namespace Terraria.PortDiag;

// Plan 70 8d2a-4a: the right-click battery. Each state is built twice on the census player (acting as the local player):
// vanilla's managed ItemSlot.RightClickCSharp, then the wrapper (native entry 896 when it admits the state). Every inventory
// row, the carried item and Main.stackSplit are compared after the click (packed item records, byte for byte).
// Prints `[SLOT-BATTERY] states N, native N, declined N, mismatches N` and one line per mismatch.
internal static unsafe class SlotClickBattery
{
	private sealed class State
	{
		internal string Name; internal int Context, Slot; internal bool ExpectNative = true;
		internal Action<Item[], int> Setup; // (inventory, slot) -> fills the slot and others
		internal Func<Item> Mouse = () => new Item();
		internal int Split, Fast, Anim; internal bool Right = true, Release = true;
	}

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
		void Add(string n, int ctx, int slot, Func<Item> inv, Func<Item> mouse = null, int split = 0, int fast = 0, int anim = 0, bool right = true, bool release = true, bool native = true)
			=> l.Add(new State { Name = n, Context = ctx, Slot = slot, Setup = (a, s) => { a[s] = inv(); a[(s + 7) % 50] = It(ItemID.Wood, 33); }, Mouse = mouse ?? (() => new Item()), Split = split, Fast = fast, Anim = anim, Right = right, Release = release, ExpectNative = native });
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
		Add("helmet, empty mouse (equip swap: managed)", 0, 31, () => It(ItemID.IronHelmet, 1), native: false);
		Add("helmet, button held", 0, 32, () => It(ItemID.IronHelmet, 1), release: false);
		Add("helmet stack 2, empty mouse", 0, 33, () => { Item i = It(ItemID.IronHelmet, 2); i.maxStack = 2; return i; });
		Add("openable bag (managed)", 0, 34, () => It(ItemID.WoodenCrate, 3), native: false);
		Add("openable bag, same in mouse", 0, 35, () => It(ItemID.WoodenCrate, 3), () => It(ItemID.WoodenCrate, 1));
		Add("item swap item (managed)", 0, 36, () => It(5325, 1), native: false);
		Add("dye (managed)", 0, 37, () => It(ItemID.RedDye, 1), native: false);
		Add("ammo context 2, equippable helmet", 2, 57, () => It(ItemID.IronHelmet, 1));
		return l;
	}

	private static byte[] Snapshot(Player p, ref int stackSplit)
	{
		int n = 59 + 1, size = sizeof(NativeItemRecord);
		byte[] b = new byte[n * size];
		fixed (byte* basePtr = b)
		{
			for (int i = 0; i < 59; i++) ItemRecordBridge.Pack(p.inventory[i], ref *(NativeItemRecord*)(basePtr + i * size));
			ItemRecordBridge.Pack(Main.mouseItem, ref *(NativeItemRecord*)(basePtr + 59 * size));
		}
		stackSplit = Main.stackSplit;
		return b;
	}

	private static void Build(Player p, State s)
	{
		for (int i = 0; i < 59; i++) p.inventory[i] = new Item();
		for (int i = 0; i < p.armor.Length; i++) p.armor[i] = new Item();
		for (int i = 0; i < p.dye.Length; i++) p.dye[i] = new Item();
		s.Setup(p.inventory, s.Slot);
		Main.mouseItem = s.Mouse();
		Main.stackSplit = s.Split; Main.superFastStack = s.Fast; Main.stackDelay = 7;
		Main.mouseRight = s.Right; Main.mouseRightRelease = s.Release;
		p.itemAnimation = s.Anim;
	}

	internal static void Run(Player p)
	{
		MethodInfo managed = typeof(ItemSlot).GetMethod("RightClickCSharp", BindingFlags.NonPublic | BindingFlags.Static);
		Item[] savedArmor = (Item[])p.armor.Clone(), savedDye = (Item[])p.dye.Clone();
		Item[] savedInv = new Item[59];
		for (int i = 0; i < 59; i++) savedInv[i] = p.inventory[i];
		Item savedMouse = Main.mouseItem;
		int savedMy = Main.myPlayer, savedAnim = p.itemAnimation, savedSplit = Main.stackSplit, savedFast = Main.superFastStack, savedDelay = Main.stackDelay;
		bool savedR = Main.mouseRight, savedRR = Main.mouseRightRelease;
		int states = 0, native = 0, declined = 0, mismatches = 0, failed = 0;
		Main.myPlayer = p.whoAmI;
		try
		{
			foreach (State s in States())
			{
				states++;
				Build(p, s);
				managed.Invoke(null, new object[] { p.inventory, s.Context, s.Slot });
				int splitA = 0, splitB = 0;
				byte[] a = Snapshot(p, ref splitA);
				Build(p, s);
				long n0 = PlayerBridge.NativeCalls(PlayerEntry.SlotRight), d0 = PlayerBridge.DeclinedCalls(PlayerEntry.SlotRight), f0 = PlayerBridge.Failures(PlayerEntry.SlotRight);
				ItemSlot.RightClick(p.inventory, s.Context, s.Slot);
				long dn = PlayerBridge.NativeCalls(PlayerEntry.SlotRight) - n0, dd = PlayerBridge.DeclinedCalls(PlayerEntry.SlotRight) - d0, df = PlayerBridge.Failures(PlayerEntry.SlotRight) - f0;
				byte[] b = Snapshot(p, ref splitB);
				native += (int)dn; declined += (int)dd; failed += (int)df;
				string where = null;
				// A declined state runs the managed body both times (TryOpenContainer draws random loot, SwapEquip moves equipment):
				// only the decline is checked.
				if (!s.ExpectNative) { }
				else if (splitA != splitB) where = "stackSplit " + splitA + " vs " + splitB;
				else
				{
					int size = sizeof(NativeItemRecord);
					for (int k = 0; k < a.Length && where == null; k++) if (a[k] != b[k]) where = (k / size == 59 ? "carried item" : "row " + (k / size)) + " byte " + (k % size);
				}
				if (df != 0) where = (where ?? "") + " (native failed)";
				if (s.ExpectNative && dn != 1) where = (where ?? "") + " (expected native, native " + dn + " declined " + dd + ")";
				if (!s.ExpectNative && dd != 1) where = (where ?? "") + " (expected decline, native " + dn + " declined " + dd + ")";
				if (where != null) { mismatches++; Console.WriteLine("[SLOT-BATTERY] MISMATCH " + s.Name + ": " + where); }
			}
		}
		finally
		{
			for (int i = 0; i < 59; i++) p.inventory[i] = savedInv[i];
			for (int i = 0; i < savedArmor.Length; i++) p.armor[i] = savedArmor[i];
			for (int i = 0; i < savedDye.Length; i++) p.dye[i] = savedDye[i];
			Main.mouseItem = savedMouse; Main.myPlayer = savedMy; p.itemAnimation = savedAnim;
			Main.stackSplit = savedSplit; Main.superFastStack = savedFast; Main.stackDelay = savedDelay; Main.mouseRight = savedR; Main.mouseRightRelease = savedRR;
		}
		Console.WriteLine("[SLOT-BATTERY] states " + states + ", native " + native + ", declined " + declined + ", failed " + failed + ", mismatches " + mismatches);
	}
}
