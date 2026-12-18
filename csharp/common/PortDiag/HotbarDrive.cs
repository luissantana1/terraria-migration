using System;
using Terraria;

namespace Terraria.PortDiag;

// Plan 72 10a.6, the live test of command kind 24 (HOTBAR_SELECT): HOTBAR_DRIVE=1 (off by default; oracle slot copies only) runs
// entry 918 for the local player at fixed ticks, the way the managed hotbar click will (PlayerBridge.RunEntry, as RunChestButton does),
// and logs the managed selection. The first version wrote a record into the local input channel (PlayerLocalInput.commands); that
// premise was wrong: the native tick reads the channel only for the hotbar-lock toggle (kind 1) and the chest records (kind 8), and
// nothing dispatches entry 918 from it. Called from SimHost.BeginTick, outside any native pump. No input device is used; nothing is saved.
// Schedule: tick 20 slot 3 (applies), tick 40 slot 5 with the locked word (declines), tick 60 slot 7 (applies), tick 80 slot 10
// (malformed, declines), tick 100 slot 0 with a reserved bit (malformed, declines).
internal static class HotbarDrive
{
	internal static readonly bool On = PortDiagEnv.Get("HOTBAR_DRIVE") == "1";
	internal const int Entry = 918; // PLAYER_ENTRY_HOTBAR_SELECT (kind 24, unit 57)

	// The driver's own count of BeginTick calls (Main.GameUpdateCount starts at 65536 in the headless run, so it is not the schedule).
	private static int _n;

	internal static void Tick()
	{
		if (!On || Main.player == null) return;
		int t = _n++;
		Player p = Main.player[Main.myPlayer];
		if (p == null) return;
		int slot = -1, word = 0;
		switch (t)
		{
			case 20: slot = 3; word = 0; break;
			case 40: slot = 5; word = 1; break;
			case 60: slot = 7; word = 0; break;
			case 80: slot = 10; word = 0; break;
			case 100: slot = 0; word = 2; break;
		}
		if (slot >= 0)
		{
			PlayerArgs a = default;
			a.I(slot); a.I(0); a.I(word);
			bool ran = PlayerBridge.RunEntry(p, Entry, ref a);
			Console.WriteLine("[HOTBAR] send tick " + t + " slot " + slot + " word " + word + " -> " + (ran ? "ran" : "declined") + " changeItem " + p.changeItem + " netMode " + Main.netMode + " myPlayer " + Main.myPlayer + " who " + p.whoAmI + " declinedCount " + PlayerBridge.DeclinedCalls(Entry));
		}
		if (t % 5 == 0 || (t >= 18 && t <= 26) || (t >= 38 && t <= 46) || (t >= 58 && t <= 66) || (t >= 78 && t <= 86) || (t >= 98 && t <= 106))
			Console.WriteLine("[HOTBAR] tick " + t + " selected " + p.selectedItem + " changeItem " + p.changeItem + " hbLocked " + p.hbLocked);
	}
}
