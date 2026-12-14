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
	internal const int Announce = 0, CoinState = 1, Notify = 2;
	internal const int FlagMouseRight = 1, FlagMouseRightRelease = 2, FlagGamepadUI = 4, FlagPending = 8, FlagCanItemSwapAt = 16, FlagOpenableBag = 32, FlagHasItemSwap = 64, FlagCanBeEquipped = 128;
	// kind B (ItemSlot.LeftClick): the u56_slot.rs SLOT_L_FLAG_* bits.
	internal const int LeftMouseLeft = 1, LeftMouseLeftRelease = 2, LeftPending = 4, LeftFitsAmmo = 8, LeftOverrideCursor = 16, LeftShiftTileEntity = 32, LeftShiftHeld = 64, LeftControlHeld = 128;
}

internal static unsafe partial class PlayerBridge
{
	private static bool ExecuteSlotCall(Player p, ref NativeNpcCommand c)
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
			default: return false;
		}
	}

	private static bool[] _canItemSwapAt;
	private static bool CanItemSwapAt(int context)
	{
		_canItemSwapAt ??= (bool[])typeof(ItemSlot).GetField("canItemSwapAt", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Static).GetValue(null);
		return _canItemSwapAt[context];
	}

	/// ItemSlot.RightClick (the rewriter's wrapper): native for the local player's own inventory, contexts 0 and 2.
	internal static void RunSlotRight(Item[] inv, int context, int slot, int entry, Action<Item[], int, int> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); managed(inv, context, slot); return; }
		Player p = Main.myPlayer >= 0 && Main.myPlayer < Main.player.Length ? Main.player[Main.myPlayer] : null;
		bool eligible = p != null && p.inventory != null && ReferenceEquals(inv, p.inventory) && (context == 0 || context == 2) && slot >= 0 && slot < 58 && Main.mouseItem != null;
		if (!eligible) { if (entry >= 0 && entry < PlayerEntry.Slots) _managed[entry]++; managed(inv, context, slot); return; }
		if (!Wants(p, entry)) { managed(inv, context, slot); return; }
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
		if (RunEntry(p, entry, ref a)) { Main.stackSplit = a.Done.Ints[0]; return; }
		managed(inv, context, slot);
	}

	/// ItemSlot.LeftClick (the rewriter's wrapper): native for the local player's own inventory, contexts 0 and 2 (plan 70 8d2a-4b).
	internal static void RunSlotLeft(Item[] inv, int context, int slot, int entry, Action<Item[], int, int> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); managed(inv, context, slot); return; }
		Player p = Main.myPlayer >= 0 && Main.myPlayer < Main.player.Length ? Main.player[Main.myPlayer] : null;
		bool eligible = p != null && p.inventory != null && ReferenceEquals(inv, p.inventory) && (context == 0 || context == 2) && slot >= 0 && slot < 58 && Main.mouseItem != null;
		if (!eligible) { if (entry >= 0 && entry < PlayerEntry.Slots) _managed[entry]++; managed(inv, context, slot); return; }
		if (!Wants(p, entry)) { managed(inv, context, slot); return; }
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
		if (RunEntry(p, entry, ref a)) return;
		managed(inv, context, slot);
	}
}
