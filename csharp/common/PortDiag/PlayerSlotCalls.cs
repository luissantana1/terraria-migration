using System;
using Terraria.GameContent.Achievements;
using Terraria.UI;

namespace Terraria.PortDiag;

// Plan 70 8d2a-4a, unit 56 (player.rs PLAYER_ENTRY_SLOT_RIGHT, rust player/u56_slot.rs): the host side of ItemSlot.RightClick.
// The rewriter mode `item-slot-boundaries` renames the managed body to RightClickCSharp (entry 896) and LeftClickCSharp (entry 897,
// plan 70 8d2a-4b) and makes the two methods call RunSlotRight and RunSlotLeft.
internal static class SlotCall
{
	internal const int Fx = 866;
	internal const int Announce = 0, CoinState = 1, Notify = 2, SoundTrash = 3, TurnToAir = 4;
	// kind E (entry 900, plan 70 8d2c): the managed bodies of RightClick's equipment branches, run as host CALLs.
	internal const int TryItemSwap = 5, SwapEquip = 6;
	// kind F (entry 901, plan 70 8d2d): the managed hide bit flip (i2 0 = hideVisibleAccessory[i3], 1 = hideMisc[i3]); the result is the new bit.
	internal const int HideToggle = 7;
	internal const int HideAccessory = 0, HideMisc = 1, HideCart = 2;
	// kind F flags: the u56_slot.rs SLOT_H_FLAG_* bits.
	internal const int HideMouseLeft = 1, HideMouseLeftRelease = 2, HideMouseAir = 4, HideOnIcon = 8;
	// kind E flags: the u56_slot.rs SLOT_E_FLAG_* bits.
	internal const int EquipMouseRight = 1, EquipMouseRightRelease = 2, EquipPending = 4, EquipGamepadUI = 8, EquipMouseCannotStack = 16, EquipOpenableBag = 32, EquipItemSwap = 64, EquipEquip = 128, EquipItemAnimation = 256;
	internal const int FlagMouseRight = 1, FlagMouseRightRelease = 2, FlagGamepadUI = 4, FlagPending = 8, FlagCanItemSwapAt = 16, FlagOpenableBag = 32, FlagHasItemSwap = 64, FlagCanBeEquipped = 128;
	// kind B (ItemSlot.LeftClick): the u56_slot.rs SLOT_L_FLAG_* bits.
	internal const int LeftMouseLeft = 1, LeftMouseLeftRelease = 2, LeftPending = 4, LeftFitsAmmo = 8, LeftOverrideCursor = 16, LeftShiftTileEntity = 32, LeftShiftHeld = 64, LeftControlHeld = 128;
	// kind D (entry 898, plan 70 8d2b): the u56_slot.rs SLOT_ALT_FLAG_* bits.
	internal const int AltMouseLeft = 1, AltMouseLeftRelease = 2, AltPending = 4, AltMenu = 8, AltShiftTileEntity = 16, AltJourney = 32;
	internal const int TrashCursor = 6;
	// kind A (entry 899, plan 70 8d2b): the u56_slot.rs SLOT_T_FLAG_* bits.
	internal const int ToggleMouseLeft = 1, ToggleMouseLeftRelease = 2, TogglePending = 4, ToggleCanFavorite = 8, ToggleShiftTileEntity = 16;
	internal const int FavoriteCursor = 3;
	// kind G (entry 902, plan 70 8d2e E-a): ItemSorting.SortChest() on the open container; i2 is the container (record.chest).
	internal const int SortChest = 9;
	// kind G button 4 glow (plan 70 8d2e E2-3, decision 48): ItemSlot.SetGlow(slot, value, chest) from the native sort's glow loop;
	// i2 slot, i3 chest (0 or 1), floats[0] the glow value. Number 8 stays reserved for SLOT_FX_CHEST_SYNC.
	internal const int SetGlow = 10;
	// kind I (command kind 9, entry 903; plan 70 8d4c, decision 61): the host route of the inventory sort. The native plan declines to
	// it (netMode 1, a SortError, a missing table or name, an overflow spawn, a SetDefaults failure); it runs vanilla
	// `ItemSorting.SortInventory()` and nothing else (the glow is set by vanilla's own loop, sound 12 is the native command after it).
	internal const int SortInventory = 11;
	// kind 10 (entry 904, plan 70 8d5f-2/-3, decision 67): the host part of the native NPC shop right click. i2 the shop row, i3 the
	// flags, i4 the sellback stack, i5 the new buy-once stack. Flags: 1 sellback (`shopSellbackHelper.Add` of the row's type and prefix),
	// 2 buy-once stock (`stack = i5`, `SetDefaults(0)` at 0), 4 `newAndShiny = false`. Number 12; 8 stays reserved.
	internal const int ShopBuyState = 12;
	internal const int ShopSellback = 1, ShopBuyOnce = 2, ShopClearNew = 4;
	// kind 11 (entry 905, plan 70 8d6c2, decision 88): the host part of one native craft (`SLOT_FX_CRAFT_GRANTED`, player.rs). i2 the
	// recipe index, i3 the created type, i4 the granted stack, i5 the prefix, i6 the flags (1 glow). Number 13; 8 stays reserved.
	internal const int CraftGranted = 13;
	internal const int CraftGlow = 1;
	// kind 12 (entry 906, plan 70 8d6d2, decision 90): ReforgeItemInReforgeSlot after the native payment. i2 the price's low word, i3 its
	// high word, i4 the flags (1 free: the price is 0). Number 14; 8 stays reserved. The coins are NOT charged here.
	internal const int ReforgeApply = 14;
	internal const int ReforgeFree = 1;
	// kind 14 (entry 908, plan 70 8e1 follow-up D, decision 101): the town NPC chat click after the native checks. i2 the NPC slot, i3 the
	// flags (reserved, 0). Number 15; 8 stays reserved.
	internal const int NpcTalk = 15;
	// kind 15 (entry 909, plan 70 8e1 follow-up D, decision 101): the elder slime's free after the native checks. i2 the NPC slot. Number 16.
	internal const int ElderSlimeFree = 16;
	// kinds 16 and 17 (entries 910 and 911, plan 70 8e3, decision 108): the hair write, and the purchase's effects with the flag. i2 the
	// style, i3 the colour (0xRRGGBB), i4 the flags (1 purchase). Number 17; 8 stays reserved. Op 18 is not used.
	internal const int HairChange = 17;
	internal const int HairPurchase = 1;
	// kind 18 (entry 912, plan 70 8e3, decision 108): the clothes window's Save (1), Cancel (2) and voice sample (3), after the native
	// checks. i2 the selector, i3 the flags (1 quiet cancel), i4 the voice variant (the sample's). Number 18; 8 stays reserved.
	internal const int DresserApply = 18;
	internal const int DresserSave = 1, DresserCancel = 2, DresserSample = 3;
	internal const int DresserQuiet = 1;
	// kind 19 (entry 913, plan 70 8f v58, decision 118): the teleport pylon's click after the native checks. i2 the index into the v58
	// pylon list (Main.PylonSystem.Pylons), i3 reserved (0). Number 19; 8 stays reserved.
	internal const int PylonTeleport = 19;
	// kind 20 (entry 914, plan 70 8g, decision 129) has NO op: the emote pick reuses CALL 631 (BuffCallEmoteLocalPlayer, MakeLocalPlayerEmote).
	// kind 21 (entry 915, plan 70 8g, decision 129): a Journey power's set after the native checks. i2 the power id (0..14, the registration order of
	// CreativePowerManager.Initialize), i3 the value (toggle 0 or 1, button 1, slider the float bits of 0..1). Number 21.
	internal const int SetPower = 21;
	// kind 22 (entry 916, plan 70 8g, user decision of 2026-12-16): the research confirm click after the native checks. i2 the item type, i3 the
	// count to sacrifice (the sender's min(remainder, slot stack)). The executor re-checks the sacrifice slot and calls CreativeUI.SacrificeItem.
	// Number 22.
	internal const int Sacrifice = 22;
	// kind 23 (entry 917, plan 71 9e follow-up, user answer 2 of 2026-12-17; extended 2026-12-18): the hover clear of newAndShiny after the native
	// checks. i2 the context (0 inventory grid or 2 ammo: slot 0..57; 3 the open chest: slot 0..39; 4 the open bank piggy, safe or forge: slot 0..39;
	// 32 the void vault: slot 0..39), i3 the slot. Number 23; the sim cannot write item rows of entry 917 (none), so the managed write is here.
	internal const int ClearNewAndShiny = 23;
	// kind 24 (entry 918, plan 72 10a.6, user approval 2026-12-18): the hotbar click after the native checks. i2 the hotbar slot (0..9), i3 reserved.
	// The executor sets Main.player[myPlayer].changeItem = slot (pristine Main.cs 44531-44538; Player.cs 25279 consumes it). Number 24.
	internal const int HotbarSelect = 24;
	// kind 25 (entry 919, plan 72 10a.6, user decisions 2026-12-18): the banner claim after the native checks. i2 the banner (0..292), i3 the
	// amount (1..65535), i4 clear_new (0 or 1). The executor is vanilla's HandleBannerClaimRequest and HandleBannerClaimResponse (granted),
	// with the fake cursor add and remove left out (they cancel). Number 25.
	internal const int ClaimBanner = 25;
	// kind 26 (entry 920, plan 72 10a.6 follow-up, user decision 2): the quick stack button's click, vanilla's Player.QuickStackAllChests (no
	// arguments). The sound 12 is the client's. Number 26.
	internal const int QuickStack = 26;
	// kind 27 (entry 921, plan 72 10a.7 item 4, decision 8e3e): an NPC chat choice's click, vanilla's `NPCInteraction.Interact()` for the
	// registry index in Ints[2] (after the Condition() check, NpcChoiceFeed.Run). The sign's entry declines (client surface). Number 27.
	internal const int NpcInteract = 27;
}

internal static unsafe partial class PlayerBridge
{
	private static bool ExecuteSlotCall(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result)
	{
		switch (c.Ints[1])
		{
			case SlotCall.Announce:
			{
				Item probe = new Item();
				probe.type = c.Ints[2];
				probe.stack = c.Ints[3];
				ItemSlot.AnnounceTransfer(new ItemSlot.ItemTransferInfo(probe, c.Ints[4], c.Ints[5]));
				return true;
			}
			case SlotCall.CoinState:
			{
				Item probe = new Item();
				probe.type = c.Ints[4];
				probe.stack = c.Ints[5];
				CoinSlot.ForceSlotState(c.Ints[2], c.Ints[3], probe);
				return true;
			}
			case SlotCall.Notify:
			{
				Item probe = new Item();
				probe.type = c.Ints[2];
				probe.stack = c.Ints[3];
				AchievementsHelper.NotifyItemPickup(p, probe);
				return true;
			}
			case SlotCall.SoundTrash:
				Terraria.Audio.SoundEngine.PlaySound(Terraria.ID.SoundID.TrashItem);
				return true;
			case SlotCall.TryItemSwap:
				// ItemSlot.TryItemSwap(inv[slot]) (private): the managed body, with AfterItemSwap's sounds and Main.stackSplit = 30.
				if (c.Ints[2] < 0 || c.Ints[2] >= p.inventory.Length) return false;
				_tryItemSwap ??= typeof(ItemSlot).GetMethod("TryItemSwap", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Static);
				_tryItemSwap.Invoke(null, new object[] { p.inventory[c.Ints[2]] });
				return true;
			case SlotCall.SwapEquip:
				// ItemSlot.SwapEquip(inv, 0, slot) (public): the managed body (dye, misc, armour and accessory swaps).
				if (c.Ints[2] < 0 || c.Ints[2] >= p.inventory.Length) return false;
				ItemSlot.SwapEquip(p.inventory, 0, c.Ints[2]);
				return true;
			case SlotCall.HideToggle:
				// kind F: the managed hide bit (`hideVisibleAccessory[slot]` or `hideMisc[slot]`) inverted, as TogglePet and the accessory click do;
				// the buff clear of TogglePet / ToggleLight is native (entry 450). The new bit goes back in IntValue.
				{
					int slot = c.Ints[3];
					if (c.Ints[2] == SlotCall.HideAccessory)
					{
						if (slot < 0 || slot >= p.hideVisibleAccessory.Length) return false;
						p.hideVisibleAccessory[slot] = !p.hideVisibleAccessory[slot];
						result->IntValue = p.hideVisibleAccessory[slot] ? 1 : 0;
						return true;
					}
					if (c.Ints[2] != SlotCall.HideMisc || slot < 0 || slot > 1) return false;
					p.hideMisc[slot] = !p.hideMisc[slot];
					result->IntValue = p.hideMisc[slot] ? 1 : 0;
					return true;
				}
			case SlotCall.SortChest:
				// kind G button 4 (plan 70 8d2e E-a): the vanilla sort of the open container. ItemSorting.SortChest reads
				// Main.player[Main.myPlayer].chest; the entry checked that it is this player and the container i2.
				{
					int chest = c.Ints[2];
					if (!ReferenceEquals(p, Main.player[Main.myPlayer]) || p.chest != chest || chest < -5) return false;
					if (ChestBridge.On) ChestBridge.BeforeNative();
					ItemSortBridge.HostRuns++;
					ItemSorting.SortChest();
					if (ChestBridge.On && chest != -1) ChestBridge.Touch(chest >= 0 ? Main.chest[chest] : p.GetCurrentContainer());
					return true;
				}
			case SlotCall.SetGlow:
				// ItemSorting's glow loop: `ItemSlot.SetGlow(num5, num4, Main.player[Main.myPlayer].chest != -1)`, the value as a float.
				if (c.Ints[2] < 0) return false;
				ItemSlot.SetGlow(c.Ints[2], c.Floats[0], c.Ints[3] != 0);
				return true;
			case SlotCall.SortInventory:
				// kind I host route (plan 70 8d4c): the vanilla sort of the managed local player's inventory, once per command. Returns
				// false (nothing sorted) when the player is not the local one or a container is open (the button is drawn only with
				// chest == -1); the entry then fails and the managed body runs, so the inventory is sorted once either way.
				if (!ReferenceEquals(p, Main.player[Main.myPlayer]) || p.chest != -1) return false;
				ItemSortBridge.InvHostRuns++;
				ItemSorting.SortInventory();
				return true;
			case SlotCall.ShopBuyState:
				// kind 10 (plan 70 8d5f-2/-3): the managed shop row of `Main.npcShop` (`HandleShopSlot`'s `inv[slot]`, the same array the
				// managed body reads). Declines (nothing changes) unless this is the local player with the shop open and no chest.
				{
					int row = c.Ints[2], flags = c.Ints[3];
					if (!ReferenceEquals(p, Main.player[Main.myPlayer]) || p.chest != -1 || Main.npcShop <= 0) return false;
					Item[] shop = Main.instance.shop[Main.npcShop].item;
					if (row < 0 || row >= shop.Length) return false;
					Item item = shop[row];
					if ((flags & SlotCall.ShopClearNew) != 0) item.newAndShiny = false;
					if ((flags & SlotCall.ShopSellback) != 0)
					{
						Item probe = new Item();
						probe.type = item.type;
						probe.prefix = item.prefix;
						probe.stack = c.Ints[4];
						Main.shopSellbackHelper.Add(probe);
					}
					if ((flags & SlotCall.ShopBuyOnce) != 0)
					{
						item.stack = c.Ints[5];
						if (item.stack <= 0) item.SetDefaults(0);
					}
					return true;
				}
			case SlotCall.CraftGranted:
				// kind 11 (plan 70 8d6c2): CraftItem_GrantItem's host part for one native craft, in vanilla's order: OnCraftItemGranted
				// (the craft text), HandleWeirdCrafts, AchievementsHelper.NotifyItemCraft and NotifyItemPickup; then, for the glow flag,
				// OnCraft's glow (`_mouseItemGlow = 1`, `_justCraftedItemType`). The rows are the sim's and are not touched here.
				{
					int recipeIndex = c.Ints[2], createdType = c.Ints[3], granted = c.Ints[4], prefix = c.Ints[5], flags = c.Ints[6];
					if (!ReferenceEquals(p, Main.player[Main.myPlayer]) || recipeIndex < 0 || recipeIndex >= Main.recipe.Length) return false;
					Recipe recipe = Main.recipe[recipeIndex];
					if (recipe == null || recipe.createItem.type != createdType) return false;
					Item craftResult = new Item();
					craftResult.type = createdType;
					craftResult.stack = granted;
					craftResult.prefix = (byte)prefix;
					PopupText.NewText(PopupTextContext.ItemCraft, craftResult, p.Center, recipe.createItem.stack);
					HandleWeirdCrafts(recipe);
					AchievementsHelper.NotifyItemCraft(recipe);
					AchievementsHelper.NotifyItemPickup(p, recipe.createItem);
					if ((flags & SlotCall.CraftGlow) != 0) SetCraftGlow(recipe.createItem.type);
					return true;
				}
			case SlotCall.ReforgeApply:
				// kind 12 (plan 70 8d6d2, decision 90): vanilla's `ReforgeItemInReforgeSlot` (Main.cs 42796) after the native coin removal. The
				// managed price is not re-derived (decision 91); the native side removed the coins, so this never charges. Declines (nothing
				// runs) unless this is the local player, the reforge menu is open, a reforge item is in the slot and the flag matches the price.
				{
					int low = c.Ints[2], high = c.Ints[3], flags = c.Ints[4];
					if (!ReferenceEquals(p, Main.player[Main.myPlayer]) || !Main.InReforgeMenu || Main.reforgeItem.type <= 0 || high < 0) return false;
					long price = ((long)high << 32) | (uint)low;
					if (((flags & SlotCall.ReforgeFree) != 0) != (price == 0)) return false;
					_reforgeApply ??= typeof(Main).GetMethod("ReforgeItemInReforgeSlot", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Static);
					_reforgeApply.Invoke(null, null);
					return true;
				}
			case SlotCall.NpcTalk:
				// kind 14 (plan 70 8e1 follow-up D, decision 101): vanilla's town NPC click (Main.cs 43966-43979) after the native checks, in its
				// order: the click flag, the gamepad release, CloseAll(quiet), dropItemCheck, SetTalkNPC, the chat text, sound 24. Declines (nothing
				// runs) unless this is the local player, the flags are 0, and the slot is a live NPC the hover loop reaches (not shimmer-transparent,
				// not the elder slime), the player is alive, is not talking to it already and has no tile interaction.
				{
					int slot = c.Ints[2], flags = c.Ints[3];
					if (!ReferenceEquals(p, Main.player[Main.myPlayer]) || flags != 0 || slot < 0 || slot >= Main.npc.Length) return false;
					NPC nPC = Main.npc[slot];
					if (!nPC.active || nPC.CurrentlyShimmerTransparent() || nPC.type == 685 || p.dead || p.talkNPC == slot || p.tileInteractionHappened) return false;
					Main.npcChatRelease = false;
					if (Terraria.GameInput.PlayerInput.UsingGamepad) p.releaseInventory = false;
					IngameUIWindows.CloseAll(quiet: true);
					p.dropItemCheck();
					p.SetTalkNPC(slot);
					Main.npcChatText = nPC.GetChat();
					Terraria.Audio.SoundEngine.PlaySound(24);
					return true;
				}
			case SlotCall.ElderSlimeFree:
				// kind 15 (plan 70 8e1 follow-up D, decision 101): vanilla's elder slime click (Main.cs 43922-43935) after the native checks: the click
				// flag, the gamepad release, TryFreeingElderSlime (the managed item 327 take, inventory or void bag), NPC.TransformElderSlime, sound 22.
				// Declines unless this is the local player, the slot is a live elder slime the hover loop reaches, the player is alive, is not talking
				// to it already and has no tile interaction. A declined take (no item) returns before the transform, as vanilla.
				{
					int slot = c.Ints[2];
					if (!ReferenceEquals(p, Main.player[Main.myPlayer]) || slot < 0 || slot >= Main.npc.Length) return false;
					NPC nPC = Main.npc[slot];
					if (!nPC.active || nPC.CurrentlyShimmerTransparent() || nPC.type != 685 || p.dead || p.talkNPC == slot || p.tileInteractionHappened) return false;
					Main.npcChatRelease = false;
					if (Terraria.GameInput.PlayerInput.UsingGamepad) p.releaseInventory = false;
					_tryFreeingElderSlime ??= typeof(Main).GetMethod("TryFreeingElderSlime", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Static);
					if (!(bool)_tryFreeingElderSlime.Invoke(null, new object[] { slot })) return false;
					NPC.TransformElderSlime(slot);
					Terraria.Audio.SoundEngine.PlaySound(22);
					return true;
				}
			case SlotCall.HairChange:
				// kinds 16 and 17 (plan 70 8e3, decision 108). The write is vanilla's picker write (Main.cs 45016 and 45041: player.hair and
				// player.hairColor, no sync). With the purchase flag it is then BuyHairWindow's effects (44601): sound 18, hairWindow off,
				// SetTalkNPC(-1), npcChatCornerItem = 0, SendData(4), FixItemsUsingPlayerColours. Declines (nothing runs) only for the
				// change, when the local player does not have the Stylist as talkNPC with the window open; a purchase never declines here,
				// because the native side has already removed the coins.
				{
					int style = c.Ints[2], colour = c.Ints[3], flags = c.Ints[4];
					bool purchase = (flags & SlotCall.HairPurchase) != 0;
					if (!ReferenceEquals(p, Main.player[Main.myPlayer])) return false;
					if (!purchase)
					{
						if (!Main.hairWindow || p.talkNPC < 0 || p.talkNPC >= Main.npc.Length || Main.npc[p.talkNPC].type != 353) return false;
						if (style < 0 || style >= Terraria.GameContent.TextureAssets.PlayerHair.Length || colour < 0 || colour > 0xFFFFFF) return false;
					}
					p.hair = style;
					p.hairColor = new Microsoft.Xna.Framework.Color((colour >> 16) & 0xFF, (colour >> 8) & 0xFF, colour & 0xFF);
					if (purchase)
					{
						Terraria.Audio.SoundEngine.PlaySound(18);
						Main.hairWindow = false;
						p.SetTalkNPC(-1);
						Main.npcChatCornerItem = 0;
						NetMessage.SendData(4, -1, -1, null, Main.myPlayer);
						Terraria.ID.ContentSamples.FixItemsUsingPlayerColours();
					}
					return true;
				}
			case SlotCall.PylonTeleport:
				// kind 19 (plan 70 8f v58, decision 118): the managed click of TeleportPylonsMapLayer.Draw (96-101), after the native checks:
				// mouseLeftRelease off, the full map closed, the gamepad buttons locked, PylonSystem.RequestTeleportation (the server checks
				// the range, the NPCs and the biome), then sound 11. Declines (nothing runs) unless this is the local player, netMode 0, and
				// the index is still in the managed list.
				{
					int index = c.Ints[2];
					if (!ReferenceEquals(p, Main.player[Main.myPlayer]) || (Main.netMode != 0 && !LinkedLocal.Active) || Main.PylonSystem == null) return false;
					if (index < 0 || index >= Main.PylonSystem.Pylons.Count) return false;
					Terraria.GameContent.TeleportPylonInfo info = Main.PylonSystem.Pylons[index];
					Main.mouseLeftRelease = false;
					Main.mapFullscreen = false;
					Terraria.GameInput.PlayerInput.LockGamepadButtons("MouseLeft");
					// The linked host is netMode 2, where the request's packet is dropped (SendToServerOrLoopback): its handler runs in place.
					if (LinkedLocal.Active) Main.PylonSystem.HandleTeleportRequest(info, p.whoAmI);
					else Main.PylonSystem.RequestTeleportation(info, Main.LocalPlayer);
					Terraria.Audio.SoundEngine.PlaySound(11);
					return true;
				}
			case SlotCall.SetPower:
				// kind 21 (plan 70 8g, decision 129): the netMode 0 loopback of CreativePowers' own UI sends (SendToServerOrLoopback ->
				// NetCreativePowersModule.Deserialize -> power.DeserializeNetMessage), done with the setter each kind's handler calls:
				// shared toggle SetPowerInfo, per-player toggle SetEnabledState(myPlayer), shared button UsePower, shared slider: the
				// target and cache set and UpdateInfoFromSliderValueCache, per-player slider PushChangeAndSetSlider. Declines (nothing runs)
				// unless this is the local player, netMode 0, the id is a registered power, IsAvailableForPlayer holds and the value fits the
				// power's kind. The powers' own network sync stays managed (nothing is sent in netMode 0).
				{
					int powerId = c.Ints[2], value = c.Ints[3];
					// Plan 72 10b: the linked host's local scope (LinkedLocal) counts as netMode 0 for the local player.
					if (!ReferenceEquals(p, Main.player[Main.myPlayer]) || (Main.netMode != 0 && !LinkedLocal.Active)) return false;
					if (powerId < 0 || powerId > ushort.MaxValue) return false;
					Terraria.GameContent.Creative.ICreativePower power;
					if (!Terraria.GameContent.Creative.CreativePowerManager.Instance.TryGetPower((ushort)powerId, out power)) return false;
					if (!Terraria.GameContent.Creative.CreativePowersHelper.IsAvailableForPlayer(power, Main.myPlayer)) return false;
					float slider = BitConverter.Int32BitsToSingle(value);
					bool sliderOk = value >= 0 && slider >= 0f && slider <= 1f;
					switch (power)
					{
						case Terraria.GameContent.Creative.CreativePowers.ASharedTogglePower shared:
							if (value != 0 && value != 1) return false;
							shared.SetPowerInfo(value != 0);
							return true;
						case Terraria.GameContent.Creative.CreativePowers.APerPlayerTogglePower perPlayer:
							if (value != 0 && value != 1) return false;
							perPlayer.SetEnabledState(Main.myPlayer, value != 0);
							return true;
						case Terraria.GameContent.Creative.CreativePowers.ASharedButtonPower button:
							if (value != 1) return false;
							button.UsePower();
							return true;
						case Terraria.GameContent.Creative.CreativePowers.ASharedSliderPower sharedSlider:
							if (!sliderOk) return false;
							_sharedSliderPending ??= typeof(Terraria.GameContent.Creative.CreativePowers.ASharedSliderPower).GetField("_needsToCommitChange", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance);
							_sharedSliderPending.SetValue(sharedSlider, false);
							sharedSlider._currentTargetValue = slider;
							sharedSlider._sliderCurrentValueCache = slider;
							sharedSlider.UpdateInfoFromSliderValueCache();
							return true;
						case Terraria.GameContent.Creative.CreativePowers.APerPlayerSliderPower perPlayerSlider:
							if (!sliderOk) return false;
							perPlayerSlider.PushChangeAndSetSlider(slider);
							return true;
						default: return false;
					}
				}
			case SlotCall.Sacrifice:
				// kind 22 (plan 70 8g, 2026-12-16): UICreativeInfiniteItemsDisplay.SacrificeWhatYouCan's write, the SacrificeItem(out n) of the
				// sacrifice SLOT (CreativeUI._itemSlotsForUI[0], private, managed: the sim cannot see it). Declines (nothing runs) unless this is the
				// local player, netMode 0, Journey, the creative menu is shown on the research page, the slot holds the item the record names, the
				// catalog knows it, and the count is exactly min(remainder, slot stack) with a remainder above 0. SacrificeItem does the rest
				// (request packet, RegisterItemSacrifice, the stack, the excess back to the player). The sounds and the animation are the UI's.
				{
					int itemType = c.Ints[2], count = c.Ints[3];
					// Plan 72 10b: the linked host's local scope (LinkedLocal) counts as netMode 0 for the local player.
					if (!ReferenceEquals(p, Main.player[Main.myPlayer]) || (Main.netMode != 0 && !LinkedLocal.Active) || !Main.IsJourneyMode) return false;
					Terraria.GameContent.Creative.CreativeUI menu = Main.CreativeMenu;
					if (!menu.Enabled || !menu.IsShowingResearchMenu()) return false;
					_sacrificeSlots ??= typeof(Terraria.GameContent.Creative.CreativeUI).GetField("_itemSlotsForUI", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance);
					Item[] slots = (Item[])_sacrificeSlots.GetValue(menu);
					Item slot = slots[Terraria.GameContent.Creative.CreativeUI.ItemSlotIndexes_SacrificeItem];
					if (slot == null || slot.IsAir || slot.type != itemType || count < 1) return false;
					int have, needed, checkedType;
					if (!menu.GetSacrificeNumbers(out checkedType, out have, out needed) || checkedType != itemType) return false;
					int remainder = Utils.Clamp(needed - have, 0, needed);
					if (remainder == 0 || System.Math.Min(remainder, slot.stack) != count) return false;
					if (LinkedLocal.Active)
					{
						// Plan 72 10b, the linked host (LinkedLocal.Active): CreativeUI.SacrificeItem's netMode 0 effects without its request
						// packet (NetManager.SendToServer asserts !dedServ and sends on a null socket here). The pristine order: register the
						// sacrifice (unless ServerSideCharacter), take the count from the slot, turn it to air at zero, spawn the excess back.
						if (!Main.ServerSideCharacter) Main.LocalPlayerCreativeTracker.ItemSacrifices.RegisterItemSacrifice(slot.type, count);
						slot.stack -= count;
						if (slot.stack <= 0) slot.TurnToAir();
						if (slot.stack > 0) slots[Terraria.GameContent.Creative.CreativeUI.ItemSlotIndexes_SacrificeItem] = Main.LocalPlayer.GetItem(slot, GetItemSettings.ReturnItemFromSlot);
						return true;
					}
					int sacrificed;
					return menu.SacrificeItem(out sacrificed) != Terraria.GameContent.Creative.CreativeUI.ItemSacrificeResult.CannotSacrifice && sacrificed == count;
				}
			case SlotCall.ClearNewAndShiny:
				// kind 23 (plan 71 9e follow-up, extended 2026-12-18): ItemSlot.LeftClick/RightClick's first write, inv[slot].newAndShiny = false, after
				// the pending return (ItemSlot.cs 893 and 1621, the same write for every array). The array is the one the context names: 0 or 2 the
				// inventory (slot 0..57); 3 the open chest, Main.chest[player.chest] (player.chest >= 0 and a chest there); 4 the open bank, piggy
				// (-2), safe (-3) or forge (-4); 32 the void vault (-5); slot 0..39 for the three chest-like contexts (ChestUI's array length 40).
				// Declines (nothing written) unless this is the local player in netMode 0, the context's container is the one open, the slot is in
				// range and no pending inventory action holds (vanilla returns before the write then). The flag is the managed Item's; the sim
				// re-derives nothing from it.
				{
					int context = c.Ints[2], slot = c.Ints[3];
					// VANILLA DIFFERENCE until step 13 (decision 113): vanilla clears the flag in multiplayer too; kinds 16-23 decline there.
					// Plan 72 10b: the linked host's local scope (LinkedLocal) counts as netMode 0 for the local player.
					if (!ReferenceEquals(p, Main.player[Main.myPlayer]) || (Main.netMode != 0 && !LinkedLocal.Active)) return false;
					Item[] inv;
					if (context == 0 || context == 2)
					{
						if (slot < 0 || slot > 57) return false;
						inv = p.inventory;
					}
					else if (context == 3)
					{
						if (p.chest < 0 || p.chest >= Main.chest.Length || Main.chest[p.chest] == null) return false;
						inv = Main.chest[p.chest].item;
					}
					else if (context == 4 || context == 32)
					{
						if (context == 4 && p.chest == -2) inv = p.bank.item;
						else if (context == 4 && p.chest == -3) inv = p.bank2.item;
						else if (context == 4 && p.chest == -4) inv = p.bank3.item;
						else if (context == 32 && p.chest == -5) inv = p.bank4.item;
						else return false;
					}
					else return false;
					if (context != 0 && context != 2 && (slot < 0 || slot > 39 || slot >= inv.Length)) return false;
					if (slot < 0 || slot >= inv.Length) return false;
					if (Main.LocalPlayerHasPendingInventoryActions()) return false;
					inv[slot].newAndShiny = false;
					return true;
				}
			case SlotCall.HotbarSelect:
				// kind 24 (plan 72 10a.6): the hotbar click. Declines (nothing written) unless this is the local player in netMode 0, the slot is
				// 0..9 and the hotbar is not locked (vanilla's click needs !hbLocked). VANILLA DIFFERENCE until step 13 (decision 113): vanilla
				// selects in multiplayer too; kind 24 declines there. The sim's Malformed, Multiplayer, NotLocal and Locked verdicts come first.
				{
					int slot = c.Ints[2];
					// Plan 72 10b: the linked host's local scope (LinkedLocal) counts as netMode 0 for the local player.
					if (!ReferenceEquals(p, Main.player[Main.myPlayer]) || (Main.netMode != 0 && !LinkedLocal.Active)) return false;
					if (slot < 0 || slot > 9 || p.hbLocked) return false;
					p.changeItem = slot;
					return true;
				}
			case SlotCall.ClaimBanner:
				// kind 25 (plan 72 10a.6): BannerClaimingUI's claim. VANILLA DIFFERENCE until step 13 (decision 113): kind 25 declines in
				// multiplayer. The linked host's local scope (LinkedLocal) counts as netMode 0. The grant follows BannerSystem.HandleBannerClaimRequest:
				// the granted number is min(amount, claimableBanners[banner]), the count drops by it, a count of 0 clears newBanner; the item
				// goes to the mouse cursor when the inventory is open and the player is alive and the stack fits, else it is spawned
				// (HandleBannerClaimResponse). clear_new also clears the highlight (the host's ClearNewBanner). Amount 0 with clear_new is
				// the hover's clear alone (user decision 2026-12-18, item 1): no grant, the highlight goes. Amount 0 without clear_new declines.
				{
					int banner = c.Ints[2], amount = c.Ints[3], clear = c.Ints[4];
					if (!ReferenceEquals(p, Main.player[Main.myPlayer]) || (Main.netMode != 0 && !LinkedLocal.Active)) return false;
					if (banner < 0 || banner >= Terraria.GameContent.BannerSystem.MaxBannerTypes || amount < 0 || amount > 65535) return false;
					if (amount == 0 && clear == 0) return false;
					ushort[] claimable = Terraria.GameContent.BannerSystem.GetClaimableBannerCounts();
					int granted = Math.Min(amount, (int)claimable[banner]);
					if (granted > 0)
					{
						claimable[banner] = (ushort)(claimable[banner] - granted);
						int item = Terraria.GameContent.BannerSystem.BannerToItem(banner);
						int left = granted;
						if ((!Main.playerInventory || p.dead || !Main.mouseItem.TryAddStack(item, ref left)) && left > 0)
						{
							p.QuickSpawnItem(p.GetItemSource_InventoryOverflow(), item, left);
						}
					}
					if ((granted > 0 && claimable[banner] == 0) || clear != 0) Terraria.GameContent.BannerSystem.ClearNewBanner(banner);
					return true;
				}
			case SlotCall.NpcInteract:
				// kind 27 (plan 72 10a.7 item 4): the local player only; netMode 0 or the linked local scope (the same gate as kind 26).
				// VANILLA DIFFERENCE until step 13: declines in multiplayer.
				if (!ReferenceEquals(p, Main.player[Main.myPlayer]) || (Main.netMode != 0 && !LinkedLocal.Active)) return false;
				return NpcChoiceFeed.Run(p, c.Ints[2]);
			case SlotCall.QuickStack:
				// kind 26 (plan 72 10a.6 follow-up): Main.cs 42741 `player[myPlayer].QuickStackAllChests()`, the local player only. Vanilla does
				// nothing while the inventory is locked (Player.cs 23368), which the managed method checks itself. The chest store is flushed
				// before the managed stack (its rows must be current) and again after it (the borrowed chests' rows reach the store before any
				// native read of this tick). VANILLA DIFFERENCE until step 13 (decision 113): kind 26 declines in multiplayer; the linked host's
				// local scope (LinkedLocal) counts as netMode 0.
				{
					if (!ReferenceEquals(p, Main.player[Main.myPlayer]) || (Main.netMode != 0 && !LinkedLocal.Active)) return false;
					if (ChestBridge.On) ChestBridge.BeforeNative();
					p.QuickStackAllChests();
					if (ChestBridge.On) ChestBridge.BeforeNative();
					return true;
				}
			case SlotCall.DresserApply:
				// kind 18 (plan 70 8e3, decision 108). Save: vanilla's SaveClothesWindow (Main.cs 45118): FixItemsUsingPlayerColours, sound 7,
				// clothesWindow off, NetMessage.SendData(4) (the appearance sync; the only commit). Cancel: CancelClothesWindow(quiet) (45093):
				// clothesWindow off, sound 11 unless quiet, the saved colours and variants back on the player, the dummy's saved pitch,
				// FixItemsUsingPlayerColours. Vanilla restores the DUMMY's pitch only, not the player's: kept. Sample: the voice box click and the
				// pitch drag's sample (Main.cs 45564-45580, 45618-45636): PlayHurtSound on the dummy with the player's variant and pitch, then the
				// dummy's voicePitchOffset = its saved voice VARIANT (the quirk of decision 110: kept, not fixed).
				// Declines (nothing runs) unless this is the local player, not netMode 0, the clothes window is open, and (sample) the record's
				// voice is the player's current variant.
				{
					int selector = c.Ints[2], flags = c.Ints[3], voice = c.Ints[4];
					if (!ReferenceEquals(p, Main.player[Main.myPlayer]) || (Main.netMode != 0 && !LinkedLocal.Active) || !Main.clothesWindow) return false;
					switch (selector)
					{
						case SlotCall.DresserSave:
							Terraria.ID.ContentSamples.FixItemsUsingPlayerColours();
							Terraria.Audio.SoundEngine.PlaySound(7);
							Main.clothesWindow = false;
							NetMessage.SendData(4, -1, -1, null, Main.myPlayer);
							return true;
						case SlotCall.DresserCancel:
						{
							Player dummy = Main.dresserInterfaceDummy;
							if (dummy == null) return false;
							Microsoft.Xna.Framework.Color[] oldColor = (Microsoft.Xna.Framework.Color[])DresserSaved("oldClothesColor");
							int oldStyle = (int)DresserSaved("oldClothesStyle");
							int oldVoice = (int)DresserSaved("oldVoiceStyle");
							Main.clothesWindow = false;
							if ((flags & SlotCall.DresserQuiet) == 0) Terraria.Audio.SoundEngine.PlaySound(11);
							p.shirtColor = oldColor[0];
							p.underShirtColor = oldColor[1];
							p.pantsColor = oldColor[2];
							p.shoeColor = oldColor[3];
							p.eyeColor = oldColor[4];
							p.skinColor = oldColor[5];
							dummy.skinVariant = oldStyle;
							dummy.voiceVariant = oldVoice;
							dummy.Male = p.Male;
							dummy.voicePitchOffset = Main.oldVoicePitch;
							p.skinVariant = dummy.skinVariant;
							p.voiceVariant = dummy.voiceVariant;
							Terraria.ID.ContentSamples.FixItemsUsingPlayerColours();
							return true;
						}
						case SlotCall.DresserSample:
						{
							Player dummy = Main.dresserInterfaceDummy;
							if (dummy == null || voice != p.voiceVariant) return false;
							int savedVoice = dummy.voiceVariant;
							Microsoft.Xna.Framework.Vector2 position = dummy.position;
							dummy.voiceVariant = p.voiceVariant;
							dummy.voicePitchOffset = p.voicePitchOffset;
							dummy.position = new Microsoft.Xna.Framework.Vector2(-1f, -1f);
							dummy.PlayHurtSound();
							dummy.position = position;
							dummy.voiceVariant = savedVoice;
							dummy.voicePitchOffset = savedVoice;
							return true;
						}
						default: return false;
					}
				}
			case SlotCall.TurnToAir:
				// ItemSlot.OverrideLeftClick's `item.TurnToAir()` on the inventory object (the managed call, so SetDefaults(0) keeps its fields).
				if (c.Ints[2] < 0 || c.Ints[2] >= p.inventory.Length) return false;
				p.inventory[c.Ints[2]].TurnToAir();
				return true;
			default: return false;
		}
	}

	// Plan 70 8e3 (kind 18): a private `Main` static the dresser's saved values live in (`oldClothesColor`, `oldClothesStyle`, `oldVoiceStyle`).
	private static object DresserSaved(string name)
	{
		return typeof(Main).GetField(name, System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Static).GetValue(null);
	}

	private static System.Reflection.MethodInfo _tryItemSwap;
	private static System.Reflection.MethodInfo _reforgeApply, _tryFreeingElderSlime;
	private static System.Reflection.FieldInfo _sharedSliderPending, _sacrificeSlots;
	private static System.Reflection.FieldInfo _craftGlowField, _craftTypeField;

	// kind 11 (plan 70 8d6c2): `Main.projectile` kills of `HandleWeirdCrafts` (the managed body of Main.cs 43532, private).
	private static void HandleWeirdCrafts(Recipe recipe)
	{
		if (recipe.createItem.type == 6148) KillProjectilesOfTypeForLocalPlayer(1093);
		if (recipe.createItem.type == 6149) KillProjectilesOfTypeForLocalPlayer(1094);
	}

	private static void KillProjectilesOfTypeForLocalPlayer(short projIdTokill)
	{
		for (int i = 0; i < 1000; i++)
		{
			Projectile projectile = Main.projectile[i];
			if (projectile.active && projectile.owner == Main.myPlayer && projectile.type == projIdTokill) projectile.Kill();
		}
	}

	// kind 11 (plan 70 8d6c2): `CraftingEffects.OnCraft`'s glow, the private statics `_mouseItemGlow = 1f` and `_justCraftedItemType`.
	private static void SetCraftGlow(int type)
	{
		Type t = typeof(Terraria.GameContent.CraftingEffects);
		_craftGlowField ??= t.GetField("_mouseItemGlow", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Static);
		_craftTypeField ??= t.GetField("_justCraftedItemType", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Static);
		_craftGlowField.SetValue(null, 1f);
		_craftTypeField.SetValue(null, type);
	}
	private static bool[] _canItemSwapAt;
	private static bool CanItemSwapAt(int context)
	{
		_canItemSwapAt ??= (bool[])typeof(ItemSlot).GetField("canItemSwapAt", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Static).GetValue(null);
		return _canItemSwapAt[context];
	}

	/// Plan 70 8d2e part D: the open container's array, when `inv` is the array of context 3 (`Main.chest[p.chest]`) or of
	/// contexts 4 and 32 (`GetCurrentContainer()`, the bank). False when the native store is off, when the client's sync
	/// (netMode 1, message 32 stays host-side) applies to context 3, or when `inv` is another array.
	internal static bool IsOpenContainer(Player p, Item[] inv, int context)
	{
		if (p == null || inv == null || !ChestBridge.On) return false;
		if (context == 3)
		{
			if (p.chest < 0 || p.chest >= Main.chest.Length || Main.netMode == 1) return false;
			Chest c = Main.chest[p.chest];
			return c != null && ReferenceEquals(c.item, inv);
		}
		if (context == 4 || context == 32)
		{
			if (p.chest > -2 || p.chest < -5) return false;
			Chest c = p.GetCurrentContainer();
			return c != null && ReferenceEquals(c.item, inv);
		}
		return false;
	}

	/// Before a native container entry: the managed changes reach the store (`ChestBridge.BeforeNative`: bank binding, flush).
	/// After it: the native rows reach the managed items (the handle's getter applies them). The negative switch
	/// `SLOT_CHEST_NEG=1` corrupts the managed copy of the slot after a native success (the battery must then fail).
	private static void AfterContainerEntry(Player p, Item[] inv, int slot)
	{
		Chest c = p.chest >= 0 ? Main.chest[p.chest] : p.GetCurrentContainer();
		ChestBridge.Touch(c);
		if (PortDiagEnv.Get("SLOT_CHEST_NEG") == "1") { inv[slot] ??= new Item(); inv[slot].stack += 1; }
	}

	/// ItemSlot.RightClick (the rewriter's wrapper): native for the local player's own inventory, contexts 0 and 2, and the
	/// open container's rows for contexts 3, 4 and 32 (plan 70 8d2e part D).
	internal static void RunSlotRight(Item[] inv, int context, int slot, int entry, Action<Item[], int, int> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); managed(inv, context, slot); return; }
		Player p = Main.myPlayer >= 0 && Main.myPlayer < Main.player.Length ? Main.player[Main.myPlayer] : null;
		bool owner = p != null && p.inventory != null && ReferenceEquals(inv, p.inventory) && (context == 0 || context == 2) && slot >= 0 && slot < 58;
		bool container = !owner && slot >= 0 && slot < (inv?.Length ?? 0) && IsOpenContainer(p, inv, context);
		bool eligible = (owner || container) && Main.mouseItem != null;
		if (!eligible) { if (entry >= 0 && entry < PlayerEntry.Slots) _managed[entry]++; managed(inv, context, slot); return; }
		if (!Wants(p, entry)) { managed(inv, context, slot); return; }
		// Plan 70 8d2c: the equipment branches of RightClick are kind E (entry 900), not this entry (context 0 only).
		if (owner && RunSlotEquipBranch(p, inv, context, slot, managed)) return;
		Item it = inv[slot];
		int flags = 0;
		if (Main.mouseRight) flags |= SlotCall.FlagMouseRight;
		if (Main.mouseRightRelease) flags |= SlotCall.FlagMouseRightRelease;
		if (Terraria.GameInput.PlayerInput.UsingGamepadUI) flags |= SlotCall.FlagGamepadUI;
		if (Main.LocalPlayerHasPendingInventoryActions()) flags |= SlotCall.FlagPending;
		if (CanItemSwapAt(context)) flags |= SlotCall.FlagCanItemSwapAt;
		int t = it.type;
		if (t >= 0 && t < ID.ItemID.Count)
		{
			if (ID.ItemID.Sets.OpenableBag[t]) flags |= SlotCall.FlagOpenableBag;
			if (ID.ItemID.Sets.HasItemSwap[t]) flags |= SlotCall.FlagHasItemSwap;
		}
		if (it.CanBeEquipped()) flags |= SlotCall.FlagCanBeEquipped;
		PlayerArgs a = default;
		a.I(context); a.I(slot); a.I(flags); a.I(Main.stackSplit); a.I(Main.superFastStack); a.I(Main.stackDelay);
		a.Loose0 = Main.mouseItem;
		a.MaxRowPlus1 = ItemRowLoose0 + 1;
		if (container) ChestBridge.BeforeNative();
		if (RunEntry(p, entry, ref a))
		{
			if (container) AfterContainerEntry(p, inv, slot);
			Main.stackSplit = a.Done.Ints[0];
			return;
		}
		managed(inv, context, slot);
	}

	/// The hide-icon click of the equipment pages (plan 70 8d2d, kind F, entry 901). `managed` is vanilla's branch for this click
	/// (the battery's transcription of Main.cs 42119-42170 and 42314-42333); a decline runs it. The click itself is `clicked`:
	/// the button held and released, the mouse air and the cursor on the icon. Returns true when the entry handled it.
	internal static bool RunSlotHide(Player p, int toggle, int slot, bool mouseLeft, bool mouseLeftRelease, bool mouseAir, bool onIcon, Action managed)
	{
		bool clicked = mouseLeft && mouseLeftRelease && mouseAir && onIcon;
		if (!Wants(p, PlayerEntry.SlotHide)) { managed(); return false; }
		int flags = 0;
		if (mouseLeft) flags |= SlotCall.HideMouseLeft;
		if (mouseLeftRelease) flags |= SlotCall.HideMouseLeftRelease;
		if (mouseAir) flags |= SlotCall.HideMouseAir;
		if (onIcon) flags |= SlotCall.HideOnIcon;
		PlayerArgs a = default;
		a.I(toggle); a.I(slot); a.I(flags);
		a.Loose0 = Main.mouseItem;
		a.MaxRowPlus1 = ItemRowLoose0 + 1;
		if (!RunEntry(p, PlayerEntry.SlotHide, ref a)) { managed(); return false; }
		// TogglePet, ToggleLight and the cart set the client's mouseLeftRelease (the accessory branch does not).
		if (clicked && toggle != SlotCall.HideAccessory) Main.mouseLeftRelease = false;
		return true;
	}

	/// ChestUI's panel button (kind G, plan 70 8d2e E-a, entry 902): button 4 (Sort) runs natively as host CALL op 9 (the vanilla
	/// `ItemSorting.SortChest`); buttons 0 to 3 and unknown ids are declined by the entry before any write, so `managed` runs.
	/// Only the local player's container is admitted here (the entry's container rule is in u56_slot.rs). Returns true when the
	/// entry handled the click; a false return has already run `managed` exactly once.
	internal static bool RunChestButton(Player p, int button, Action managed)
	{
		if (!PortDiagEnv.PlayerLive || p == null || Main.myPlayer != p.whoAmI || !Wants(p, PlayerEntry.ChestButton)) { managed(); return false; }
		// E-c: LootAll reads `IsVoidVaultEnabled` (a bit the player update refreshes as HasItem(4131)) as HasItem(4131); a world chest with a stale bit runs managed.
		if (button == ChestButtonCommand.LootAll && p.chest >= 0 && p.IsVoidVaultEnabled != p.HasItem(4131)) { _managed[PlayerEntry.ChestButton]++; managed(); return false; }
		// Plan 70 8d2e E2-3: the names of the native sort, once (decision 47), and the world word the native defaults read.
		ItemSortBridge.EnsureNames();
		ItemDefaultsBridge.PushWorldConditions();
		PlayerArgs a = default;
		a.I(button); a.I(0); a.I(0);
		// The pickup popups and notifies of LootAll travel in loose row 59 (a scratch Item: the host's CALLs 858 and 859 read it).
		a.Loose0 = new Item();
		a.MaxRowPlus1 = ItemRowLoose0 + 1;
		if (ChestBridge.On) ChestBridge.BeforeNative();
		if (RunEntry(p, PlayerEntry.ChestButton, ref a))
		{
			AfterChestButton(p, button);
			return true;
		}
		managed();
		return false;
	}

	/// After a native sort: the managed copy reaches the store on the next flush. The negative switch `CHEST_BUTTON_NEG=1` adds one
	/// to the first occupied row of the open container (the battery must then fail).
	private static void AfterChestButton(Player p, int button)
	{
		// E-b: DepositAll and QuickStack write the store's rows; ChestBridge.Touch applies them to the managed items of the open container.
		if (ChestBridge.On && (button == ChestButtonCommand.DepositAll || button == ChestButtonCommand.QuickStack || button == ChestButtonCommand.LootAll || button == ChestButtonCommand.Restock || button == ChestButtonCommand.Sort) && p.chest != -1 && p.chest >= -5)
		{
			ChestBridge.Touch(p.chest >= 0 ? Main.chest[p.chest] : p.GetCurrentContainer());
			// E-c: LootAll from a world chest can put items into the void vault (the native store row), so its managed copy is applied too.
			if (button == ChestButtonCommand.LootAll && p.chest >= 0) ChestBridge.Touch(p.bank4);
		}
		if (PortDiagEnv.Get("CHEST_BUTTON_NEG") != "1" || p.chest < -5 || p.chest == -1) return;
		Item[] arr = p.chest >= 0 ? Main.chest[p.chest].item : p.GetCurrentContainer().item;
		foreach (Item it in arr) { if (it != null && it.type > 0 && it.stack > 0) { it.stack += 1; return; } }
	}

	/// The inventory sort button's click (plan 70 8d4c, command kind 9, entry 903, decision 58). Called where vanilla's click body runs
	/// (Main.cs 42777-42782): `managed` is that body after its gate, `ItemSorting.SortInventory()` then `SoundEngine.PlaySound(12)`,
	/// and a decline runs it once. The gate's pending half (Main.cs 42772, `!LocalPlayerHasPendingInventoryActions()`) is checked first:
	/// with a pending action there is no click, so nothing runs (false, `managed` not run). Returns true when the entry handled the
	/// click (native, or with the host CALL 11); the native entry plays sound 12 itself, so `managed` must not run after a true.
	/// The negative switch `INV_SORT_NEG=1` adds one to the first occupied inventory row after a native success (the battery must fail).
	internal static bool RunInvSort(Player p, Action managed)
	{
		if (Main.LocalPlayerHasPendingInventoryActions()) return false;
		if (!PortDiagEnv.PlayerLive || p == null || Main.myPlayer != p.whoAmI || !Wants(p, PlayerEntry.InvSort)) { managed(); return false; }
		// The names and the world word the native sort reads (as the chest sort, decisions 47 and 48).
		ItemSortBridge.EnsureNames();
		ItemDefaultsBridge.PushWorldConditions();
		// The pending half is 0 here: the gate above is the vanilla click gate, so the entry never sees a pending action.
		PlayerArgs a = default;
		a.I(0); a.I(0); a.I(0);
		a.Loose0 = new Item();
		a.MaxRowPlus1 = ItemRowLoose0 + 1;
		if (RunEntry(p, PlayerEntry.InvSort, ref a))
		{
			if (PortDiagEnv.Get("INV_SORT_NEG") == "1") CorruptFirstInventoryRow(p);
			return true;
		}
		managed();
		return false;
	}

	private static void CorruptFirstInventoryRow(Player p)
	{
		for (int i = 0; i < 58; i++)
		{
			Item it = p.inventory[i];
			if (it != null && it.type > 0 && it.stack > 0) { it.stack += 1; return; }
		}
	}

	/// ItemSlot.LeftClick (the rewriter's wrapper): native for the local player's own inventory, contexts 0 and 2 (plan 70 8d2a-4b).
	internal static void RunSlotLeft(Item[] inv, int context, int slot, int entry, Action<Item[], int, int> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); managed(inv, context, slot); return; }
		Player p = Main.myPlayer >= 0 && Main.myPlayer < Main.player.Length ? Main.player[Main.myPlayer] : null;
		bool owner = p != null && p.inventory != null && ReferenceEquals(inv, p.inventory) && (context == 0 || context == 2) && slot >= 0 && slot < 58;
		bool container = !owner && slot >= 0 && slot < (inv?.Length ?? 0) && IsOpenContainer(p, inv, context);
		bool eligible = (owner || container) && Main.mouseItem != null;
		if (!eligible) { if (entry >= 0 && entry < PlayerEntry.Slots) _managed[entry]++; managed(inv, context, slot); return; }
		if (!Wants(p, entry)) { managed(inv, context, slot); return; }
		if (owner)
		{
			// Plan 70 8d2b: a release with cursor 6 is OverrideLeftClick's trash case, the entry 898 (kind D), not a pick.
			if (Main.mouseLeft && Main.mouseLeftRelease && Main.cursorOverride == SlotCall.TrashCursor) { RunSlotAltTrash(p, inv, context, slot, managed); return; }
			// Plan 70 8d2b: a release with cursor 3 is OverrideLeftClick's favourite case (kind A, entry 899).
			if (Main.mouseLeft && Main.mouseLeftRelease && Main.cursorOverride == SlotCall.FavoriteCursor) { RunSlotToggle(p, inv, context, slot, managed); return; }
		}
		int flags = 0;
		if (Main.mouseLeft) flags |= SlotCall.LeftMouseLeft;
		if (Main.mouseLeftRelease) flags |= SlotCall.LeftMouseLeftRelease;
		if (Main.LocalPlayerHasPendingInventoryActions()) flags |= SlotCall.LeftPending;
		if (Main.mouseItem.FitsAmmoSlot()) flags |= SlotCall.LeftFitsAmmo;
		int co = Main.cursorOverride;
		if (co == 2 || co == 3 || (co >= 6 && co <= 10)) flags |= SlotCall.LeftOverrideCursor;
		if (p.tileEntityAnchor.IsInValidUseTileEntity() && ItemSlot.ShiftInUse) flags |= SlotCall.LeftShiftTileEntity;
		if (Main.keyState.PressingShift()) flags |= SlotCall.LeftShiftHeld;
		if (Main.keyState.PressingControl()) flags |= SlotCall.LeftControlHeld;
		PlayerArgs a = default;
		a.I(context); a.I(slot); a.I(flags);
		a.Loose0 = Main.mouseItem;
		a.MaxRowPlus1 = ItemRowLoose0 + 1;
		// A container release with an overriding cursor (trash, favourite, shift transfers, sell) is declined by the entry itself.
		if (container) ChestBridge.BeforeNative();
		if (RunEntry(p, entry, ref a))
		{
			if (container) AfterContainerEntry(p, inv, slot);
			return;
		}
		managed(inv, context, slot);
	}

	/// ItemSlot.RightClick's equipment branches (plan 70 8d2c, kind E, entry 900): context 0, a held button, the mouse air or not
	/// stackable with the slot, and the item-swap or the equip case. Returns false when the click is not such a branch (entry 896 runs);
	/// a bag, the gamepad UI and every other case stay with 896 (its declines). The bodies run as host CALLs (ops 5 and 6).
	private static bool RunSlotEquipBranch(Player p, Item[] inv, int context, int slot, Action<Item[], int, int> managed)
	{
		if (context != 0 || !Main.mouseRight || Main.mouseItem == null) return false;
		Item it = inv[slot];
		int t = it.type;
		bool known = t >= 0 && t < ID.ItemID.Count;
		bool cannotStack = Main.mouseItem.IsAir || !Item.CanStack(it, Main.mouseItem);
		bool openable = known && ID.ItemID.Sets.OpenableBag[t];
		bool itemSwap = CanItemSwapAt(context) && it.stack == 1 && known && ID.ItemID.Sets.HasItemSwap[t];
		bool equip = it.stack == 1 && (it.CanBeEquipped() || it.dye > 0);
		if (!cannotStack || openable || !(itemSwap || equip) || Terraria.GameInput.PlayerInput.UsingGamepadUI) return false;
		int flags = 0;
		if (Main.mouseRight) flags |= SlotCall.EquipMouseRight;
		if (Main.mouseRightRelease) flags |= SlotCall.EquipMouseRightRelease;
		if (Main.LocalPlayerHasPendingInventoryActions()) flags |= SlotCall.EquipPending;
		if (Terraria.GameInput.PlayerInput.UsingGamepadUI) flags |= SlotCall.EquipGamepadUI;
		if (cannotStack) flags |= SlotCall.EquipMouseCannotStack;
		if (openable) flags |= SlotCall.EquipOpenableBag;
		if (itemSwap) flags |= SlotCall.EquipItemSwap;
		if (equip) flags |= SlotCall.EquipEquip;
		if (p.itemAnimation > 0) flags |= SlotCall.EquipItemAnimation;
		PlayerArgs a = default;
		a.I(context); a.I(slot); a.I(flags);
		a.Loose0 = Main.mouseItem;
		a.MaxRowPlus1 = ItemRowLoose0 + 1;
		if (!Wants(p, PlayerEntry.SlotEquip)) { managed(inv, context, slot); return true; }
		if (!RunEntry(p, PlayerEntry.SlotEquip, ref a)) managed(inv, context, slot);
		return true;
	}

	/// ItemSlot.OverrideLeftClick's trash case (cursor 6, plan 70 8d2b, kind D): native entry 898 for the local player's own inventory,
	/// contexts 0 and 2. The client's choice (`ShiftInUse`, the menus, the journey mode) is passed as flags; a decline runs the managed body.
	private static void RunSlotAltTrash(Player p, Item[] inv, int context, int slot, Action<Item[], int, int> managed)
	{
		if (!Wants(p, PlayerEntry.SlotAlt)) { managed(inv, context, slot); return; }
		int flags = 0;
		if (Main.mouseLeft) flags |= SlotCall.AltMouseLeft;
		if (Main.mouseLeftRelease) flags |= SlotCall.AltMouseLeftRelease;
		if (Main.LocalPlayerHasPendingInventoryActions()) flags |= SlotCall.AltPending;
		if (p.chest != -1 || Main.npcShop > 0 || Main.CreativeMenu.IsShowingResearchMenu() || Main.InReforgeMenu || Main.InGuideCraftMenu) flags |= SlotCall.AltMenu;
		// ShiftInUse includes ItemSlot.ShiftForcedOn (the gamepad hint's forced shift): the forced value is folded into this bit.
		if (p.tileEntityAnchor.IsInValidUseTileEntity() && ItemSlot.ShiftInUse) flags |= SlotCall.AltShiftTileEntity;
		if (Main.IsJourneyMode) flags |= SlotCall.AltJourney;
		PlayerArgs a = default;
		a.I(context); a.I(slot); a.I(Main.cursorOverride); a.I(flags);
		a.Loose0 = Main.mouseItem;
		a.Loose1 = p.trashItem;
		a.MaxRowPlus1 = ItemRowLoose0 + 2;
		if (RunEntry(p, PlayerEntry.SlotAlt, ref a)) return;
		managed(inv, context, slot);
	}

	private static bool[] _canFavoriteAt;
	private static bool CanFavoriteAt(int context)
	{
		_canFavoriteAt ??= (bool[])typeof(ItemSlot).GetField("canFavoriteAt", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Static).GetValue(null);
		return _canFavoriteAt[context];
	}

	/// ItemSlot.OverrideLeftClick's favourite case (cursor 3, plan 70 8d2b, kind A): native entry 899 for the local player's own inventory,
	/// contexts 0 and 2. Declines (the managed body) when `canFavoriteAt` is false or the tile-entity shift path is taken.
	private static void RunSlotToggle(Player p, Item[] inv, int context, int slot, Action<Item[], int, int> managed)
	{
		if (!Wants(p, PlayerEntry.SlotToggle)) { managed(inv, context, slot); return; }
		int flags = 0;
		if (Main.mouseLeft) flags |= SlotCall.ToggleMouseLeft;
		if (Main.mouseLeftRelease) flags |= SlotCall.ToggleMouseLeftRelease;
		if (Main.LocalPlayerHasPendingInventoryActions()) flags |= SlotCall.TogglePending;
		if (CanFavoriteAt(context)) flags |= SlotCall.ToggleCanFavorite;
		if (p.tileEntityAnchor.IsInValidUseTileEntity() && ItemSlot.ShiftInUse) flags |= SlotCall.ToggleShiftTileEntity;
		PlayerArgs a = default;
		a.I(context); a.I(slot); a.I(flags);
		a.Loose0 = Main.mouseItem;
		a.MaxRowPlus1 = ItemRowLoose0 + 1;
		if (RunEntry(p, PlayerEntry.SlotToggle, ref a)) return;
		managed(inv, context, slot);
	}
}

