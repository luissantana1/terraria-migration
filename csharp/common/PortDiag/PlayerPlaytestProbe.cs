using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection;

namespace Terraria.PortDiag;

// Read-only accessors over PlayerBridge's per-entry counters for the client play test (csharp/client/PortDiag/PlayerPlaytest.cs,
// plans/58 gate D5). Nothing here changes a counter or a call.
internal static unsafe partial class PlayerBridge
{
	internal static long[] PlaytestEntryNative() => (long[])_native.Clone();
	internal static long[] PlaytestEntryManaged() => (long[])_managed.Clone();
	internal static long[] PlaytestEntryFailures() => (long[])_failures.Clone();
	internal static long[] PlaytestEntryThrown() => (long[])_thrown.Clone();
	internal static long[] PlaytestEntryDeclined() => (long[])_declined.Clone();
	internal static int PlaytestEntries => PlayerEntry.Slots;
	/// The unit a counter entry belongs to (16 entries per unit, see UnitNames).
	internal static string PlaytestUnitName(int entry) => entry / 16 < UnitNames.Length ? UnitNames[entry / 16] : "?";

	/// Every member name the player bridge looks up on Player by string (GetField/GetMethod/GetProperty on typeof(Player),
	/// generated from csharp/common/PortDiag/Player*.cs). A name that does not exist on Player at all makes the executor
	/// that reads it fail at run time, so the play test checks them at start (ReflectionCheck). The binding flags of each
	/// lookup are checked by review: a NonPublic-only lookup of a public member returns null.
	internal static readonly string[] ReflectedPlayerNames =
	{
		"_blackListedTileCoordsForGrappling",
		"_bloodButchererMax5",
		"_channelShotCache",
		"_debuffsDamageTrackerSource",
		"_framesLeftEligibleForDeadmansChestDeathAchievement",
		"_localMinionRespawner",
		"_sizzleAudioHandle",
		"_tentacleSpikesMax5",
		"AdjustRespawnTimerForWorldJoining",
		"AllowShimmerDodge",
		"AutoFinchStaff",
		"ClosestSpectatablePlayerTo",
		"DoUnbreakableWallScan",
		"DropItemFromExtractinator",
		"EndOngoingTorchGodEvent",
		"ExtractinatorUse",
		"FindItem",
		"GetHurtTile",
		"GetMinecartDamage",
		"GetPickaxeDamage",
		"GetRespawnTime",
		"GetSparkleGuitarTarget",
		"HandleSpectatingControls",
		"ItemCheck_ApplyHoldStyle",
		"ItemCheck_ApplyUseStyle",
		"ItemCheck_CutTiles",
		"ItemCheck_GetTileCutIgnoreList",
		"MakeFloorDust",
		"PlayDeathSound",
		"ProcessPendingRefunds",
		"Spawn_GetPositionAtSpawn",
		"Spawn_GetPositionAtWorldSpawn",
		"SpawnHallucinationCSharp",
		"SpectateNextClosestPlayer",
		"SpectateNextPlayer",
		"TorchGodsFlavor",
		"TryFindingShimmerFreeSpot",
		"TryOpeningInGameOptionsBasedOnInput",
		"TryReplantingTree",
		"TrySyncingInput",
		"UpdateAbigailStatus",
		"UpdateBiomesIfMovedEnoughForBlackFade",
		"UpdateCSharp",
		"UpdateStormTigerStatus",
		"VampireSeedSunlightExposure",
		"talkNPC"
	};
	/// The names in ReflectedPlayerNames that Player does not declare (none expected).
	internal static string[] ReflectionCheck()
	{
		var declared = new HashSet<string>(typeof(Player).GetMembers(BindingFlags.Instance | BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic).Select(m => m.Name));
		return ReflectedPlayerNames.Where(n => !declared.Contains(n)).ToArray();
	}
}
