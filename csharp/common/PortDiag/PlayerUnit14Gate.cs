using Terraria.Audio;
using Terraria.GameContent.Golf;
using Terraria.GameContent.UI;
using Terraria.ID;

namespace Terraria.PortDiag;

// ABI 33 unit 14 `gate` (plans/58, plans/player-itemcheck-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u14_gate.rs. Presentation and service ids 214000..=214999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
//
//   214001 presentation  QuickMana: SoundEngine.PlaySound(item(i1).UseSound, position) (ABI 39 part 6a)
//   214100 service  ItemCheck_CheckCanUse_Inner facts for item row i1 (all side-effect free): Ints[0] = bits
//                   0 pending inventory actions (local player only), 1 WiresUI tool mode has a wire/actuator,
//                   2 IsADD2Turret[shoot], 3 NPC.CanReleaseNPCs(whoAmI) (makeNPC > 0 only), 4 Main.runningCollectorsEdition,
//                   5 mount.Active && DismountOnItemUse && CanDismount, 6 IsAPhaseblade[shoot], 7 TurretFeature[shoot],
//                   8 MinionTargetingFeature[shoot], 9 GolfHelper.IsPlayerHoldingClub, 10 ZoneCorrupt, 11 ZoneJungle,
//                   12 ZoneSnow, 13 NPC.downedGolemBoss, 14 NPC.AnyDanger() and 15 NPC.AnyoneNearCultists() (type 3601
//                   only)
//   214101 service  Player.WouldSpotOverlapWithSentry(i1, i2, i3 != 0) -> BoolValue / IntValue
//   214102 service  WorldGen.CanKillTile(i1, i2) -> BoolValue / IntValue
//   214103 service  (int)p.ammoCyclingMode -> IntValue
//   214104 service  p.mount.CanMount(i1, p) -> BoolValue / IntValue
internal static unsafe partial class PlayerBridge
{
	private const int U14QuickManaSound = 214001, U14GateFacts = 214100, U14WouldSpotOverlapWithSentry = 214101, U14CanKillTile = 214102, U14AmmoCyclingMode = 214103, U14CanMount = 214104;

	static partial void PresentationUnit14(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case U14QuickManaSound:
			{
				// QuickMana (ABI 39 part 6a): SoundEngine.PlaySound(item.UseSound, position) (position, not Center).
				Item item = ItemAtRow(p, c.Ints[1], _depth - 1);
				if (item == null) return;
				SoundEngine.PlaySound(item.UseSound, p.position);
				handled = true;
				return;
			}
		}
	}

	static partial void ServiceUnit14(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case U14GateFacts:
			{
				Item item = ItemAtRow(p, c.Ints[1], _depth - 1);
				if (item == null) return; // unhandled: a row without an item is a native failure
				result->Ints[0] = U14GateFactBits(p, item);
				handled = true;
				return;
			}
			case U14WouldSpotOverlapWithSentry:
				U14Bool(result, Player.WouldSpotOverlapWithSentry(c.Ints[1], c.Ints[2], c.Ints[3] != 0));
				handled = true;
				return;
			case U14CanKillTile:
				U14Bool(result, WorldGen.CanKillTile(c.Ints[1], c.Ints[2]));
				handled = true;
				return;
			case U14AmmoCyclingMode:
				result->IntValue = (int)p.ammoCyclingMode;
				handled = true;
				return;
			case U14CanMount:
				if (c.Ints[1] < 0 || c.Ints[1] >= MountID.Count) return; // unhandled: IndexOutOfRange in pristine
				U14Bool(result, p.mount.CanMount(c.Ints[1], p));
				handled = true;
				return;
		}
	}

	private static void U14Bool(NativePlayerHostResult* result, bool value)
	{
		result->BoolValue = (byte)(value ? 1 : 0);
		result->IntValue = value ? 1 : 0;
	}

	private static bool U14ProjSet(bool[] set, int t) => t >= 0 && t < set.Length && set[t];

	private static int U14GateFactBits(Player p, Item item)
	{
		int bits = 0;
		void Set(int bit, bool value) { if (value) bits |= 1 << bit; }
		int shoot = item.shoot;
		Set(0, p.whoAmI == Main.myPlayer && Main.LocalPlayerHasPendingInventoryActions());
		Set(1, (WiresUI.Settings.ToolMode & (WiresUI.Settings.MultiToolMode.Red | WiresUI.Settings.MultiToolMode.Green | WiresUI.Settings.MultiToolMode.Blue | WiresUI.Settings.MultiToolMode.Yellow | WiresUI.Settings.MultiToolMode.Actuator)) != 0);
		Set(2, shoot > -1 && U14ProjSet(ProjectileID.Sets.IsADD2Turret, shoot));
		Set(3, item.makeNPC > 0 && NPC.CanReleaseNPCs(p.whoAmI));
		Set(4, Main.runningCollectorsEdition);
		Set(5, p.mount.Active && p.mount.DismountOnItemUse && p.mount.CanDismount(p));
		Set(6, U14ProjSet(ProjectileID.Sets.IsAPhaseblade, shoot));
		Set(7, shoot > 0 && U14ProjSet(ProjectileID.Sets.TurretFeature, shoot));
		Set(8, shoot > 0 && U14ProjSet(ProjectileID.Sets.MinionTargetingFeature, shoot));
		Set(9, GolfHelper.IsPlayerHoldingClub(p));
		Set(10, p.ZoneCorrupt);
		Set(11, p.ZoneJungle);
		Set(12, p.ZoneSnow);
		Set(13, NPC.downedGolemBoss);
		if (item.type == 3601)
		{
			Set(14, NPC.AnyDanger());
			Set(15, NPC.AnyoneNearCultists());
		}
		return bits;
	}
}
