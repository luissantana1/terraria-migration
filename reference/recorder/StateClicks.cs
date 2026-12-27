// Plan 75, 15b-8: the clicks in the windows as command records (trs_game/src/commands.rs), run by vanilla's own methods, and the scene that makes them
// (tools/play-ticks.sh with PARTS=clicks). A line `u kind a b c` of calls.txt is one record; what is held is in its `held` hash.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Creative;
using Terraria.ID;
using Terraria.UI;

namespace Terraria.PortDiag;

internal static class StateClicks
{
	private const BindingFlags All = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static | BindingFlags.Instance;
	private static object Do(string name, params object[] args) => typeof(Main).GetMethod(name, All).Invoke(null, args);

	internal static Item[] Slots(Player p, int context) => context switch
	{
		0 or 1 or 2 => p.inventory,
		3 => p.chest >= 0 ? Main.chest[p.chest]?.item : null,
		4 => p.chest == -2 ? p.bank.item : p.chest == -3 ? p.bank2.item : p.chest == -4 ? p.bank3.item : null,
		32 => p.chest == -5 ? p.bank4.item : null,
		8 or 9 or 10 or 11 => p.armor,
		12 => p.dye,
		15 => Main.npcShop > 0 ? Main.instance.shop[Main.npcShop].item : null,
		16 or 17 or 18 or 19 or 20 => p.miscEquips,
		33 => p.miscDyes,
		_ => null,
	};

	internal static void Run(Player p, int kind, int a, int b, int c)
	{
		switch (kind)
		{
			case 1: p.hbLocked = !p.hbLocked; break;
			case 2: case 3: case 4: case 5: case 6: case 10:
			{
				int context = kind == 10 ? 15 : a, slot = kind == 10 ? a : b; bool right = kind == 10 ? b == 1 : kind is 4 or 6;
				Item[] inv = Slots(p, context);
				if (inv == null || slot < 0 || slot >= inv.Length) return;
				if (context is >= 8 and <= 12 && !p.IsItemSlotUnlockedAndUsable(slot) && !Main.mouseItem.IsAir) return;
				if (kind == 10 && (c >> 16 & 1) != 0) return; // the item goes into the chat line: the client's
				bool l = Main.mouseLeft, lr = Main.mouseLeftRelease, r = Main.mouseRight, rr = Main.mouseRightRelease;
				bool on = kind == 10 || (c & 1) != 0, fresh = kind == 10 ? (c & 0xff) <= 1 : (c & 2) != 0;
				if (right) { Main.mouseRight = on; Main.mouseRightRelease = fresh; } else { Main.mouseLeft = on; Main.mouseLeftRelease = fresh; }
				if (kind == 4) { Main.superFastStack = c >> 8 & 0xff; Main.stackDelay = c >> 16 & 0xff; Main.stackSplit = c >> 24 & 0xff; }
				else if (kind == 10) { Main.stackSplit = c & 0xff; Main.superFastStack = c >> 8 & 0xff; }
				else Main.stackSplit = 0;
				Main.cursorOverride = kind == 2 ? 3 : kind == 5 ? 6 : -1;
				if (right) ItemSlot.RightClick(inv, context, slot); else ItemSlot.LeftClick(inv, context, slot);
				Main.cursorOverride = -1;
				Main.mouseLeft = l; Main.mouseLeftRelease = lr; Main.mouseRight = r; Main.mouseRightRelease = rr;
				break;
			}
			case 7:
				if (a == 0) p.hideVisibleAccessory[b] = !p.hideVisibleAccessory[b]; else if (a == 1 && b == 0) p.TogglePet(); else if (a == 1) p.ToggleLight(); else if (a == 2) p.enabledSuperCart = !p.enabledSuperCart;
				break;
			case 8:
				if (p.chest == -1) return;
				if (a == 0) ChestUI.LootAll(); else if (a == 1) ChestUI.DepositAll(); else if (a == 2) ChestUI.QuickStack(); else if (a == 3) ChestUI.Restock(); else ItemSorting.SortChest();
				break;
			case 9: ItemSorting.SortInventory(); break;
			case 11:
			{
				Main.stackSplit = c & 0xff; Main.superFastStack = c >> 8 & 0xff; Main.stackDelay = c >> 17 & 0xff;
				bool quick = (c >> 27 & 1) != 0;
				CraftingRequests.CraftItem(Main.recipe[a], quick ? 1 : (Main.superFastStack + 1) * ((c >> 26 & 1) != 0 ? 10 : 1), quick);
				break;
			}
			case 12:
			{
				long price = (long)b << 32 | (uint)a;
				if (Main.InReforgeMenu && Main.reforgeItem.type > 0 && p.BuyItem(price)) Do("ReforgeItemInReforgeSlot");
				break;
			}
			case 13: if (p.dead && p.AllowsRespawnTimerSkip()) { p.releaseJump = false; p.SkipRespawnTime(); } break;
			case 14: case 15:
			{
				NPC n = Main.npc[a];
				if (p.dead || p.talkNPC == a || p.tileInteractionHappened || !n.active || n.CurrentlyShimmerTransparent() || n.type == 685 != (kind == 15)) return;
				Main.npcChatRelease = false;
				if (kind == 15) { if ((bool)Do("TryFreeingElderSlime", a)) NPC.TransformElderSlime(a); return; }
				IngameUIWindows.CloseAll(quiet: true); p.dropItemCheck(); p.SetTalkNPC(a); Main.npcChatText = n.GetChat();
				break;
			}
			case 16: case 17:
				if (!Main.hairWindow || p.talkNPC < 0 || Main.npc[p.talkNPC].type != 353 || kind == 17 && !p.BuyItem(c)) return;
				p.hair = a; p.hairColor = new Microsoft.Xna.Framework.Color(b >> 16 & 0xff, b >> 8 & 0xff, b & 0xff);
				if (kind == 17) Main.BuyHairWindow();
				break;
			case 18: if (!Main.clothesWindow) return; if (a == 1) Main.SaveClothesWindow(); else if (a == 2) Main.CancelClothesWindow((c & 8) != 0); break;
			case 19:
				if (a >= Main.PylonSystem.Pylons.Count) return;
				Main.mouseLeftRelease = false; Main.mapFullscreen = false; Main.PylonSystem.HandleTeleportRequest(Main.PylonSystem.Pylons[a], p.whoAmI);
				break;
			case 20: GameContent.UI.EmoteBubble.MakeLocalPlayerEmote(a); break;
			case 21: Power((ushort)a, b); break;
			case 22:
			{
				var slots = (Item[])typeof(CreativeUI).GetField("_itemSlotsForUI", All).GetValue(Main.CreativeMenu);
				if (!Main.IsJourneyMode || slots[0].type != a) return;
				// The packet of a sacrifice has no socket to go to here: the effects of `SacrificeItem` without it, as the linked host has them.
				var made = Main.LocalPlayerCreativeTracker.ItemSacrifices; Item s = slots[0];
				if (!made.TryGetSacrificeNumbers(s.type, out int have, out int need)) return;
				int n = Math.Min(Utils.Clamp(need - have, 0, need), s.stack);
				if (n == 0) return;
				made.RegisterItemSacrifice(s.type, n); s.stack -= n; if (s.stack <= 0) s.TurnToAir();
				if (s.stack > 0) slots[0] = p.GetItem(s, GetItemSettings.ReturnItemFromSlot);
				break;
			}
			case 23: { Item[] inv = Slots(p, a); if (inv != null && b < inv.Length && !Main.LocalPlayerHasPendingInventoryActions()) inv[b].newAndShiny = false; break; }
			case 24: if (!p.hbLocked) p.changeItem = a; break;
			case 25: if (b > 0) typeof(BannerSystem).GetMethod("HandleBannerClaimRequest", All).Invoke(null, new object[] { a, (ushort)b, p.whoAmI }); if ((c & 1) != 0) BannerSystem.ClearNewBanner(a); break;
			case 26: p.QuickStackAllChests(); break;
			case 27:
			{
				NPCInteraction i = NPCInteractions.All[a];
				if (p.talkNPC == -1 || i is NPCInteractions.Actions.OpenSign || !i.Condition()) return;
				i.Interact();
				break;
			}
			case 28: if (Main.npc[a].active && Main.npc[a].townNPC) WorldGen.kickOut(a); break;
			case 29:
				if (!WorldGen.InWorld(a, b, 10) || c != -1 && !(Main.npc[c].active && Main.npc[c].townNPC)) return;
				if (!WorldGen.MoveTownNPC(a, b, c)) return;
				if (c == -1) Main.NewText(Lang.inter[39].Value, 255, 240, 20); else WorldGen.moveRoom(a, b, c);
				break;
			// The scene's own: not records of the link.
			// No window can open without textures: the old crafting window, no hint of the shared loadouts.
			case 98: p.SetTalkNPC(-1); Main.CancelHairWindow(); break;
			case 99: Player.Settings.CraftingGridControl = Player.Settings.CraftingGridMode.Classic; Player.Settings.ShowLoadoutShareHint = false; break;
			case 100: p.KillMe(PlayerDeathReason.ByOther(0), 9999.0, 0); break;
			case 101: Main.OpenClothesWindow(); break;
			case 102: BannerSystem.GetClaimableBannerCounts()[a] = (ushort)b; break;
			case 103: Main.GameMode = a; p.difficulty = (byte)b; break;
			case 104: ((Item[])typeof(CreativeUI).GetField("_itemSlotsForUI", All).GetValue(Main.CreativeMenu))[0].SetDefaults(a); ((Item[])typeof(CreativeUI).GetField("_itemSlotsForUI", All).GetValue(Main.CreativeMenu))[0].stack = b; break;
			// A chest or a bank opens; the player stands beside it.
			case 105:
				if (a >= 0) typeof(Player).GetMethod("OpenChest", All).Invoke(p, new object[] { Main.chest[a].x, Main.chest[a].y, a });
				else { Main.playerInventory = true; p.chest = a; p.chestX = (int)(p.Center.X / 16f); p.chestY = (int)(p.Center.Y / 16f); }
				break;
			case 106: Main.playerInventory = a != 0; break;
			case 107: Main.reforgeItem.SetDefaults(a); break;
			default: throw new Exception("no command " + kind);
		}
	}

	private static void Power(ushort id, int value)
	{
		if (!CreativePowerManager.Instance.TryGetPower(id, out ICreativePower power) || !CreativePowersHelper.IsAvailableForPlayer(power, Main.myPlayer)) return;
		float slider = BitConverter.Int32BitsToSingle(value);
		var io = new System.IO.MemoryStream();
		var w = new System.IO.BinaryWriter(io);
		// What the player's own packet holds, back from the loopback.
		if (power is CreativePowers.ASharedTogglePower st) { st.SetPowerInfo(value != 0); return; }
		if (power is CreativePowers.APerPlayerTogglePower pt) { pt.SetEnabledState(Main.myPlayer, value != 0); return; }
		if (power is CreativePowers.ASharedButtonPower sb) { Recorder.Do(sb, typeof(CreativePowers.ASharedButtonPower), "UsePower"); return; }
		if (power is CreativePowers.ASharedSliderPower ss) { typeof(CreativePowers.ASharedSliderPower).GetField("_needsToCommitChange", All).SetValue(ss, false); Type sl = typeof(CreativePowers.ASharedSliderPower); Recorder.Set(ss, sl, "_currentTargetValue", slider); Recorder.Set(ss, sl, "_sliderCurrentValueCache", slider); Recorder.Do(ss, sl, "UpdateInfoFromSliderValueCache"); return; }
		var pp = (CreativePowers.APerPlayerSliderPower)power;
		typeof(CreativePowers.APerPlayerSliderPower).GetField("_currentTargetValue", All).SetValue(pp, slider); typeof(CreativePowers.APerPlayerSliderPower).GetField("_needsToCommitChange", All).SetValue(pp, false); Recorder.Set(pp, typeof(CreativePowers.APerPlayerSliderPower), "_sliderCurrentValueCache", slider);
		w.Write((byte)Main.myPlayer); w.Write(slider); io.Position = 0; pp.DeserializeNetMessage(new System.IO.BinaryReader(io), Main.myPlayer);
	}

	/// Everything the player holds or has stored, for the hash.
	internal static IEnumerable<Item> Held(Player p) => p.inventory.Concat(p.armor).Concat(p.dye).Concat(p.miscEquips).Concat(p.miscDyes).Concat(p.bank.item).Concat(p.bank2.item).Concat(p.bank3.item).Concat(p.bank4.item)
		.Concat(new[] { p.trashItem, Main.mouseItem, Main.guideItem, Main.reforgeItem }).Concat(p.chest >= 0 ? Main.chest[p.chest].item : new Item[0]);

	private static readonly int[] Folk = { 17, 18, 19, 20, 22, 38, 54, 107, 108, 124, 142, 160, 178, 207, 208, 209, 227, 228, 229, 353, 368, 369, 441, 453, 550, 588, 633, 637, 638, 656, 663, 670, 678, 679, 680, 681, 682, 683, 684, 685, 37 };

	/// Six rounds: chests and banks, the equipment, crafting, talking and shopping, a tinkerer, Journey.
	internal static void Scene(Player p, int n, int size, Random dice, Action<char, int, int, int, int> call, Action<int> wait)
	{
		void U(int kind, int a = 0, int b = 0, int c = 0) { call('u', kind, a, b, c); }
		void Fill() { for (int k = 0; k < 50; k++) if (dice.Next(4) != 0) { int t = dice.Next(1, ItemID.Count); call('g', k, t, dice.Next(1, 60), 0); } for (int k = 0; k < 4; k++) call('g', 50 + k, 71 + k, 90, 0); for (int k = 54; k < 58; k++) call('g', k, new[] { 40, 97, 71, 75 }[dice.Next(4)], 50, 0); }
		int Left(bool fresh = true) => 1 | (fresh ? 2 : 0);
		void Some(int[] contexts, int times)
		{
			for (int k = 0; k < times; k++)
			{
				int x = contexts[dice.Next(contexts.Length)]; Item[] inv = Slots(p, x); if (inv == null) continue;
				int s = x switch { 1 => dice.Next(50, 54), 2 => dice.Next(54, 58), 8 => dice.Next(3), 9 => dice.Next(10, 13), 10 => dice.Next(3, 10), 11 => dice.Next(13, 20), 16 => 4, 17 => 3, 18 => 2, 19 => 0, 20 => 1, 0 => dice.Next(50), _ => dice.Next(inv.Length) };
				switch (dice.Next(9))
				{
					case 0: case 1: case 2: case 3: U(3, x, s, Left()); break;
					case 4: U(4, x, s, 1 | 2); break;
					case 5: for (int r = 0; r < 4; r++) U(4, x, s, 1 | dice.Next(3) << 8 | 5 << 16 | 1 << 24); break;
					case 6: U(5, x, s, Left()); break;
					case 7: U(2, x, s, Left()); break;
					case 8: U(23, x, s); break;
				}
				if (dice.Next(3) == 0) wait(1);
			}
		}
		void Talk(int type)
		{
			call('n', type, dice.Next(-60, 61), -10, 0); wait(1);
			int slot = Main.npc.ToList().FindIndex(x => x.active && x.type == type); if (slot >= 0) U(14 + (type == 685 ? 1 : 0), slot);
		}
		U(99);
		switch (n % 6)
		{
			case 0:
				for (int r = 0; r < 14; r++)
				{
					Fill(); int k = dice.Next(3) == 0 ? -dice.Next(2, 6) : -1;
					if (k == -1) for (int t = 0; t < 400 && k < 0; t++) { int i = dice.Next(Main.maxChests); if (Main.chest[i] != null && Main.tile[Main.chest[i].x, Main.chest[i].y].active() && TileID.Sets.BasicChest[Main.tile[Main.chest[i].x, Main.chest[i].y].type]) k = i; }
					if (k == -1) k = -2;
					if (k >= 0) { call('t', Main.chest[k].x, Main.chest[k].y + 2, 0, 0); if (Main.chest[k].item[0] == null) continue; }
					U(105, k); wait(1); if (p.chest == -1) U(105, k);
					Some(new[] { 0, 0, 1, 2, k >= 0 ? 3 : k == -5 ? 32 : 4 }, 24);
					for (int b = 0; b < 5; b++) { U(8, dice.Next(5)); if (dice.Next(3) == 0) { wait(1); Some(new[] { 0, k >= 0 ? 3 : k == -5 ? 32 : 4 }, 4); } }
					U(26); U(106, 0); wait(3); U(9); wait(2);
				}
				break;
			case 1:
				U(106, 1);
				for (int r = 0; r < 16; r++)
				{
					Fill(); var all = Enumerable.Range(1, ItemID.Count - 1).Select(t => { var i = new Item(); i.SetDefaults(t); return i; }).Where(i => r % 3 == 0 ? i.accessory : r % 3 == 1 ? i.headSlot > 0 || i.bodySlot > 0 || i.legSlot > 0 : i.dye > 0 || i.mountType >= 0 || i.buffType > 0 || Main.projHook[i.shoot]).ToList();
					for (int k = 0; k < 30; k++) call('g', k, all[dice.Next(all.Count)].type, 1, 0);
					Some(new[] { 0, 0, 8, 9, 10, 10, 11, 12, 16, 17, 18, 19, 20, 33 }, 40);
					for (int k = 0; k < 6; k++) U(6, 0, dice.Next(30), 3);
					U(7, 0, dice.Next(3, 10)); U(7, 1, dice.Next(2)); U(7, 2); U(1); U(24, dice.Next(10)); wait(4);
				}
				break;
			case 2:
				U(106, 1);
				for (int r = 0; r < 120; r++)
				{
					Recipe q = Main.recipe[dice.Next(Recipe.numRecipes)]; int k = 0;
					if (r % 6 == 0) { for (int s = 0; s < 40; s++) call('g', s, 0, 0, 0); if (Main.mouseItem.type > 0) U(3, 0, 49, 3); }
					foreach (Item i in q.requiredItem) if (i.type > 0 && k < 15) call('g', k++, i.type, i.stack * dice.Next(1, 5), 0);
					int at = Array.IndexOf(Main.recipe, q);
					for (int s = 0; s < 3; s++) U(11, at, 0, dice.Next(3) << 8 | (dice.Next(4) == 0 ? 1 << 26 : 0) | (dice.Next(5) == 0 ? 1 << 27 : 0));
					if (r % 4 == 0) wait(1);
				}
				break;
			case 3:
				for (int r = 0; r < Folk.Length * 2; r++)
				{
					call('c', 0, 0, 0, 0); if (r % 5 == 0) Fill(); call('v', 0, dice.Next(2), 0, 0); call('v', 2, dice.Next(2), 0, 0);
					Talk(Folk[r % Folk.Length]); wait(1);
					for (int k = 0; k < NPCInteractions.All.Count; k++) if (dice.Next(3) != 0) { U(27, k); if (Main.npcShop > 0) { Some(new[] { 0, 1, 15 }, 6); for (int s = 0; s < 8; s++) U(10, dice.Next(40), dice.Next(2), dice.Next(3) << 8); if (r % 2 == 0) wait(1); } if (Main.hairWindow) { U(16, dice.Next(100), dice.Next(1 << 24)); if (dice.Next(2) == 0) U(17, dice.Next(100), dice.Next(1 << 24), 20000); } }
					if (Main.hairWindow && r % 2 == 0) U(98); wait(2); if (Main.hairWindow) U(98);
				}
				U(101); wait(1); U(18, 2); U(101); U(18, 1); wait(1);
				break;
			case 4:
				for (int r = 0; r < 12; r++)
				{
					call('c', 0, 0, 0, 0); Fill(); Talk(107); wait(1);
					for (int k = 0; k < NPCInteractions.All.Count; k++) if (!Main.InReforgeMenu) U(27, k);
					for (int s = 0; s < 6; s++) { U(107, new[] { 3507, 39, 95, 3069, 1309, 4672, 112, 49, 53 }[dice.Next(9)]); for (int k = 0; k < 3; k++) U(12, dice.Next(100, 20000)); wait(1); }
					for (int k = 0; k < 6; k++) U(20, dice.Next(151));
					for (int k = 0; k < 4; k++) { int b = dice.Next(1, 290); U(102, b, 5); U(25, b, dice.Next(1, 7), dice.Next(2)); }
					for (int k = 0; k < 12; k++) { int x = Main.spawnTileX + dice.Next(-80, 81), y = Main.spawnTileY + dice.Next(-30, 20); int m = Main.npc.ToList().FindIndex(q => q.active && q.townNPC); U(29, x, y, dice.Next(2) == 0 ? -1 : m); if (k % 5 == 0 && m >= 0) U(28, m); }
					for (int k = 0; k < Math.Min(3, Main.PylonSystem.Pylons.Count); k++) { U(19, k); wait(2); }
					U(100); wait(3); for (int k = 0; k < 3; k++) { U(13); wait(2); } call('v', 4, 400, 0, 0); wait(30);
				}
				break;
			default:
				U(103, 3, 3);
				for (int r = 0; r < 30; r++)
				{
					int id = dice.Next(16); float f = dice.Next(5) * 0.25f;
					var power = CreativePowerManager.Instance.TryGetPower((ushort)id, out ICreativePower w) ? w : null;
					U(21, id, power is CreativePowers.ASharedButtonPower ? 1 : power is CreativePowers.ASharedSliderPower or CreativePowers.APerPlayerSliderPower ? BitConverter.SingleToInt32Bits(f) : dice.Next(2));
					for (int k = 0; k < 4; k++) { int t = dice.Next(1, ItemID.Count); U(104, t, dice.Next(1, 120)); U(22, t); }
					call('v', 4, 400, 0, 0); wait(20);
				}
				for (int id = 0; id < 16; id++) { CreativePowerManager.Instance.TryGetPower((ushort)id, out ICreativePower w); if (w is CreativePowers.ASharedTogglePower or CreativePowers.APerPlayerTogglePower) U(21, id, 0); }
				U(103, 0, 0); wait(3);
				break;
		}
	}
}
