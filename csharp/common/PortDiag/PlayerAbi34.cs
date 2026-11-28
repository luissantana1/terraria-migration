using System;
using System.Collections.Generic;
using System.Reflection;
using System.Runtime.InteropServices;
using Terraria.DataStructures;
using Terraria.ID;

namespace Terraria.PortDiag;

// ABI 34 (plans/58, N34-001): the host side of the buff / equipment / regen scaffolding that is not the item table
// (PlayerItems.cs) or the pump (PlayerBridge.cs). Rust side: rust/crates/terraria_rs/src/player/buffs.rs and player.rs.
//
// * The buff table: BuffID.Sets and the Main buff arrays, one NativePlayerBuffInfo per buff type, pushed once at startup
//   (trs_player_set_buff_table); native AddBuff and UpdateBuffs read it.
// * Set bonuses: service 200001 answers ArmorSetBonuses.GetCompleteSet(...)'s Effect as an index into
//   ArmorSetBenefitNames (player.rs ARMOR_SET_BENEFITS, the same order); unit 34 runs the effect natively.

/// One buff type's facts (player/buffs.rs BuffInfo).
[StructLayout(LayoutKind.Sequential, Pack=1)]
internal struct NativePlayerBuffInfo
{
	internal uint Flags;
	internal int AddTimeCap, MountType, SortingPriorityFood;
}

internal static unsafe partial class PlayerBridge
{
	private static bool At(bool[] set, int t) => set != null && t >= 0 && t < set.Length && set[t];

	/// Startup: pack and push the buff table. False (native path off) when Rust refuses it.
	private static bool PushBuffTable()
	{
		int count = BuffID.Count;
		NativePlayerBuffInfo[] rows = new NativePlayerBuffInfo[count];
		for (int t = 0; t < count; t++)
		{
			uint f = 0;
			if (At(Main.debuff, t)) f |= 1u << 0;
			if (At(Main.pvpBuff, t)) f |= 1u << 1;
			if (At(Main.persistentBuff, t)) f |= 1u << 2;
			if (At(Main.vanityPet, t)) f |= 1u << 3;
			if (At(Main.lightPet, t)) f |= 1u << 4;
			if (At(Main.meleeBuff, t)) f |= 1u << 5;
			if (At(Main.buffNoSave, t)) f |= 1u << 6;
			if (At(Main.buffNoTimeDisplay, t)) f |= 1u << 7;
			if (At(Main.buffDoubleApply, t)) f |= 1u << 8;
			if (At(BuffID.Sets.IsWellFed, t)) f |= 1u << 9;
			if (At(BuffID.Sets.IsFedState, t)) f |= 1u << 10;
			if (At(BuffID.Sets.IsAnNPCWhipDebuff, t)) f |= 1u << 11;
			if (At(BuffID.Sets.TimeLeftDoesNotDecrease, t)) f |= 1u << 12;
			if (At(BuffID.Sets.CanBeRemovedByNetMessage, t)) f |= 1u << 13;
			if (At(BuffID.Sets.IsAFlaskBuff, t)) f |= 1u << 14;
			if (At(BuffID.Sets.BuffTimeIsExtendedWithGameDifficulty, t)) f |= 1u << 15;
			if (At(BuffID.Sets.BuffTimeIsExtendedByDeadCellsPotionStationBuff, t)) f |= 1u << 16;
			if (At(BuffID.Sets.NurseCannotRemoveDebuff, t)) f |= 1u << 17;
			rows[t].Flags = f;
			rows[t].AddTimeCap = BuffID.Sets.AddBuffTimeAdditivelyToCap[t];
			rows[t].MountType = BuffID.Sets.MountType[t];
			rows[t].SortingPriorityFood = BuffID.Sets.SortingPriorityFoodBuffs[t];
		}
		int status;
		fixed (NativePlayerBuffInfo* r = rows) status = trs_player_set_buff_table(r, count, sizeof(NativePlayerBuffInfo));
		Console.WriteLine("[PLAYER] buff table: " + count + " types" + (status == 0 ? ", ok" : ", refused (status " + status + ")"));
		return status == 0;
	}

	/// ArmorSetBonuses.Benefits methods in player.rs ARMOR_SET_BENEFITS order (service 200001 answers an index here).
	private static readonly string[] ArmorSetBenefitNames =
	{
		"Tiki", "Spooky", "Bee", "Spider", "Solar", "Vortex", "Nebula", "Stardust", "Forbidden", "SquireTier2",
		"ApprenticeTier2", "HuntressTier2", "MonkTier2", "SquireTier3", "ApprenticeTier3", "HuntressTier3", "MonkTier3",
		"ObsidianOutlaw", "ChlorophyteMelee", "ChlorophyteSummon", "Chlorophyte", "Angler", "Cactus", "Turtle",
		"CobaltCaster", "CobaltMelee", "CobaltRanged", "MythrilCaster", "MythrilMelee", "MythrilRanged", "AdamantiteCaster",
		"AdamantiteMelee", "AdamantiteRanged", "Palladium", "Orichalcum", "Titanium", "HallowedSummoner", "Hallowed",
		"CrystalAssassin", "Crimson", "SpectreHealing", "SpectreDamage", "Meteor", "Frost", "Jungle", "Molten", "Snow",
		"Mining", "Wizard", "MagicHat", "ShadowScale", "BeetleDefense", "BeetleDamage", "Gladiator", "Ninja", "Fossil",
		"Necro", "Pumpkin", "Platinum", "MetalTier2", "MetalTier1", "Shroomite", "Wood", "AshWood"
	};

	/// Startup: every Benefits method is named in the list, and every registered set's Effect is one of them.
	private static bool ArmorSetBenefitsCheck()
	{
		List<string> problems = new List<string>();
		foreach (MethodInfo m in typeof(ArmorSetBonuses.Benefits).GetMethods(BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.DeclaredOnly))
			if (Array.IndexOf(ArmorSetBenefitNames, m.Name) < 0) problems.Add(m.Name + " not listed");
		int sets = 0;
		foreach (ArmorSetBonus b in ArmorSetBonuses.All)
		{
			sets++;
			if (b.Effect == null || b.Effect.Method.DeclaringType != typeof(ArmorSetBonuses.Benefits) || Array.IndexOf(ArmorSetBenefitNames, b.Effect.Method.Name) < 0) problems.Add("set " + b.Head + "/" + b.Body + "/" + b.Legs + " effect outside Benefits");
		}
		Console.WriteLine("[PLAYER] armor set bonuses: " + ArmorSetBenefitNames.Length + " benefits, " + sets + " sets" + (problems.Count == 0 ? ", ok" : "; problems: " + string.Join("; ", problems)));
		return problems.Count == 0;
	}

	/// Service 200001: the complete set's Effect as an index into ArmorSetBenefitNames, -1 when no set is complete, -2 when
	/// the effect is not listed (the service then fails and the entry runs managed).
	private static int ArmorSetBenefitIndex(Player p)
	{
		ArmorSetBonus set = ArmorSetBonuses.GetCompleteSet(new ArmorSetBonus.QueryContext(p));
		if (set == null) return -1;
		int k = set.Effect == null ? -1 : Array.IndexOf(ArmorSetBenefitNames, set.Effect.Method.Name);
		return k >= 0 ? k : -2;
	}
}
