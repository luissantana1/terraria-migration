using System;
using System.Reflection;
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

	// Plan 72, 10a.7 follow-up item 1 (decision 1: achievements as single-player, linked scope only): true from the first linked tick.
	// The rewriter's `achievements-linked` edits read it: AchievementInitializer.Load's netMode gate opens, and the manager's Save and
	// Load return at once (the linked host neither writes nor reads achievements.dat; local saves are step 15b). Unlinked: never set.
	internal static bool AchievementsOn { get; private set; }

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
			EnableAchievements();
		}
		_savedMyPlayer = Main.myPlayer;
		Main.myPlayer = SyntheticPlayer.Slot;
		Active = true;
	}

	// The manager and the advisor are created as vanilla's client Initialize does (`Main.cs` 10811-10812; the dedicated host never runs
	// that code). AchievementInitializer.Load then registers the achievements (the netMode gate opens under AchievementsOn). The
	// completion event goes to the popup feed (0x86, record type 4); the chat line and the sound are vanilla's own subscription.
	private static void EnableAchievements()
	{
		AchievementsOn = true;
		const BindingFlags flags = BindingFlags.NonPublic | BindingFlags.Instance;
		typeof(Main).GetField("_achievements", flags).SetValue(Main.instance, new Terraria.Achievements.AchievementManager());
		typeof(Main).GetField("_achievementAdvisor", flags).SetValue(Main.instance, new Terraria.UI.AchievementAdvisor());
		Terraria.Initializers.AchievementInitializer.Load();
		Main.Achievements.OnAchievementCompleted += Terraria.PortDiag.PopupFeed.NewAchievement;
		Console.WriteLine("[HOST] linked achievements: manager on, registered in place of the netMode 2 gate");
	}

	internal static void End()
	{
		if (!Active) return;
		Main.myPlayer = _savedMyPlayer;
		Active = false;
	}
}
