using System;
using Terraria;

namespace Terraria.PortDiag;

// Plan 72 10b, user decision 2026-12-18 (linked host, temporary until 10b): with TRS_HOST_PORT set the headless host STAYS
// netMode 2 (dedicated). During each linked tick its local player is the client's player: slot 0 (SyntheticPlayer, a plain
// character, created once at start with no scripted actions), and Main.myPlayer names that slot from SimHost.BeginTick (after the
// transport read, so the client's input is in place) to SimHost.EndTick. The local-only actions then apply (PLAYER_WORLD_LINKED_LOCAL
// in BuildInput tells the sim the scope is on). Without TRS_HOST_PORT every method here is inert (Begin and End do nothing).
// The accepted differences of this mode are listed in plan 72, "## Accepted differences until 10b (dedicated host while linked)".
internal static class LinkedLocal
{
	private static bool _created;
	private static int _savedMyPlayer;

	// True between Begin and End (the linked tick's local scope).
	internal static bool Active { get; private set; }

	internal static void Begin()
	{
		if (!HostTransport.Enabled || Active) return;
		if (!_created)
		{
			_created = true;
			SyntheticPlayer.Activate();
			// A spawned character starts its fall at the spawn row (vanilla spawn). Without it, the first landing counts a fall from row 0
			// and kills the player (fall damage is local-only, so the oracle's remote synthetic player never saw it).
			Main.player[SyntheticPlayer.Slot].fallStart = (int)(Main.player[SyntheticPlayer.Slot].position.Y / 16f);
			Console.WriteLine("[HOST] linked local player: slot " + SyntheticPlayer.Slot + " active " + Main.player[SyntheticPlayer.Slot].active + " (netMode " + Main.netMode + ")");
		}
		_savedMyPlayer = Main.myPlayer;
		Main.myPlayer = SyntheticPlayer.Slot;
		Active = true;
	}

	internal static void End()
	{
		if (!Active) return;
		Main.myPlayer = _savedMyPlayer;
		Active = false;
	}
}
