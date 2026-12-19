using System;
using System.Collections.Generic;
using Microsoft.Xna.Framework;
using Terraria.GameContent;

namespace Terraria.PortDiag;

// Plan 72, 10a.7 item 4 (NPC choices, 8e3e, no bump): the NPC chat's choices come from vanilla's own registry, `NPCInteractions.All`
// (server/Terraria/GameContent/NPCInteractions.cs). Each tick the host lists the entries whose `Condition()` holds for the talked
// NPC, with `GetText()`, `ShowExclamation` and `TryAddCoins` (the coin row and the chat colour it may set). The client draws them
// (`NpcChatPanel.DrawButtons`) and a click sends kind 27 (`NPC_INTERACT`, entry 921, CALL op 27) with the registry index; the host
// runs `Condition()` again and then `Interact()`. The sign's button (OpenSign) is not run here: it opens the virtual keyboard
// (`IngameFancyUI.OpenVirtualKeyboard`), a client surface that the 1.0 scope does not carry (plan 72, "## 10a.7 close-out").
internal static class NpcChoiceFeed
{
	// The frame (kind 0x88, a down-frame before the snapshot): an 8-byte header (kind; flags byte at 1: bit 0 the local player is
	// talking to an NPC; two zero bytes; the choice count u16 at 4; two zero bytes), then one record per choice, in registry order:
	// index u16 (the position in NPCInteractions.All), flags u8 (bit 0 ShowExclamation, bit 1 the coin row, bit 2 the chat colour
	// that follows), tag u8 (0 generic, 1 StylistHairWindow, 2 OpenSign, 3 OpenShop: the client reads them, the host does not),
	// coin value i64, the chat colour r, g, b, a (u8 x 4), the text length u16 (UTF-16 units, at most ChoiceTextUnits) and the units.
	internal const byte ChoiceKind = 0x88;
	internal const int ChoiceHeaderBytes = 8;
	internal const int ChoiceRecordBytes = 18;
	internal const int ChoiceMax = 128;
	internal const int ChoiceTextUnits = 128;
	internal const byte TagGeneric = 0, TagHair = 1, TagSign = 2, TagShop = 3;

	internal static byte TagOf(NPCInteraction it)
	{
		if (it is NPCInteractions.Actions.StylistHairWindow) return TagHair;
		if (it is NPCInteractions.Actions.OpenSign) return TagSign;
		if (it is NPCInteractions.Actions.OpenShop) return TagShop;
		return TagGeneric;
	}

	internal static byte[] Build()
	{
		var recs = new List<byte>();
		int count = 0;
		Player lp = Main.myPlayer >= 0 && Main.myPlayer < Main.player.Length ? Main.player[Main.myPlayer] : null;
		bool talking = lp != null && lp.talkNPC != -1;
		if (talking)
		{
			var all = NPCInteractions.All;
			for (int i = 0; i < all.Count && count < ChoiceMax; i++)
			{
				NPCInteraction it = all[i];
				bool show;
				string text;
				Color chat = Color.White;
				int coin = 0;
				bool hasCoin;
				try
				{
					if (!it.Condition()) continue;
					show = it.ShowExclamation;
					text = it.GetText() ?? "";
					hasCoin = it.TryAddCoins(ref chat, out coin) && coin > 0;
				}
				catch (Exception e)
				{
					// A choice whose vanilla code throws is left out (logged once per index): the rest of the list stays right.
					Console.WriteLine("[NPC-CHOICE] registry index " + i + " (" + it.GetType().Name + ") left out: " + e.Message);
					continue;
				}
				int units = Math.Min(text.Length, ChoiceTextUnits);
				int flags = (show ? 1 : 0) | (hasCoin ? 2 : 0) | (hasCoin ? 4 : 0);
				recs.Add((byte)i); recs.Add((byte)(i >> 8));
				recs.Add((byte)flags);
				recs.Add(TagOf(it));
				long c = coin;
				for (int k = 0; k < 8; k++) recs.Add((byte)(c >> (8 * k)));
				recs.Add(chat.R); recs.Add(chat.G); recs.Add(chat.B); recs.Add(chat.A);
				recs.Add((byte)units); recs.Add((byte)(units >> 8));
				for (int u = 0; u < units; u++) { char ch = text[u]; recs.Add((byte)ch); recs.Add((byte)(ch >> 8)); }
				count++;
			}
		}
		int payload = ChoiceHeaderBytes + recs.Count;
		byte[] b = new byte[4 + payload];
		uint len = (uint)payload;
		b[0] = (byte)len; b[1] = (byte)(len >> 8); b[2] = (byte)(len >> 16); b[3] = (byte)(len >> 24);
		b[4] = ChoiceKind;
		b[5] = (byte)(talking ? 1 : 0);
		b[8] = (byte)count; b[9] = (byte)(count >> 8);
		recs.CopyTo(0, b, 4 + ChoiceHeaderBytes, recs.Count);
		return b;
	}

	// Kind 27's executor (PlayerSlotCalls, SlotCall.NpcInteract): the local player must be talking to an NPC, the registry index must
	// be in range and its Condition() must hold; the sign's entry is not run (its keyboard is the client's). Returns whether it ran.
	internal static bool Run(Player p, int index)
	{
		if (p == null || p.talkNPC == -1) return false;
		var all = NPCInteractions.All;
		if (index < 0 || index >= all.Count) return false;
		NPCInteraction it = all[index];
		if (it is NPCInteractions.Actions.OpenSign) return false;
		if (!it.Condition()) return false;
		it.Interact();
		return true;
	}
}
