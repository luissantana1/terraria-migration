// ABI 34 integration gate I4 (unit 30 `equips`) CALLs 640..647 (plans/58, the gate). Each runs one managed statement of
// UpdateEquips / SpawnHallucination / RefreshInfoAccsFromTeamPlayers on the real objects. Dispatched from PlayerCalls.cs
// ExecuteCall, before the reflected range. The managed bodies named <Name>CSharp are the rewriter's copies of the pristine
// methods (the wrappers call them when the entry is not native); the loops below call them directly, so a managed loop
// does not re-enter the native pump.
using System.Collections.Generic;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.DataStructures;
using Terraria.ID;

namespace Terraria.PortDiag;

internal static unsafe partial class PlayerBridge
{
	internal const int EquipCallTeamInfoAccs = 640, EquipCallBank4Refresh = 641, EquipCallMountUpdateAfterEquips = 642,
		EquipCallDpsEndNow = 643, EquipCallTileIsTorch = 644, EquipCallSceneHasClock = 645,
		EquipCallSpawnHallucinationBody = 646, EquipCallIsAKite = 647;

	private static readonly MethodInfo _refreshInfoAccsCs = typeof(Player).GetMethod("RefreshInfoAccsFromItemTypeCSharp", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _refreshMechanicalCs = typeof(Player).GetMethod("RefreshMechanicalAccsFromItemTypeCSharp", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);

	private static bool ExecuteEquipCall(Player p, int id, ref NativeNpcCommand c, NativePlayerHostResult* result, int depth)
	{
		int a1 = c.Ints[1];
		switch (id)
		{
			case EquipCallTeamInfoAccs:
			{
				// RefreshInfoAccsFromTeamPlayers (pristine 12741-12814), the loop after the native netMode / myPlayer check.
				for (int i = 0; i < 255; i++)
				{
					if (i == p.whoAmI || !Main.player[i].active || Main.player[i].dead || Main.player[i].team != p.team || Main.player[i].team == 0)
						continue;
					int num = 800;
					if ((Main.player[i].Center - p.Center).Length() < (float)num)
					{
						if (Main.player[i].accWatch > p.accWatch) p.accWatch = Main.player[i].accWatch;
						if (Main.player[i].accCompass > p.accCompass) p.accCompass = Main.player[i].accCompass;
						if (Main.player[i].accDepthMeter > p.accDepthMeter) p.accDepthMeter = Main.player[i].accDepthMeter;
						if (Main.player[i].accFishFinder) p.accFishFinder = true;
						if (Main.player[i].accWeatherRadio) p.accWeatherRadio = true;
						if (Main.player[i].accThirdEye) p.accThirdEye = true;
						if (Main.player[i].accJarOfSouls) p.accJarOfSouls = true;
						if (Main.player[i].accCalendar) p.accCalendar = true;
						if (Main.player[i].accStopwatch) p.accStopwatch = true;
						if (Main.player[i].accOreFinder) p.accOreFinder = true;
						if (Main.player[i].accCritterGuide) p.accCritterGuide = true;
						if (Main.player[i].accDreamCatcher) p.accDreamCatcher = true;
						if (Main.player[i].hasLuck_LuckyHorseshoe) p.hasLuck_LuckyHorseshoe = true;
						if (Main.player[i].hasLuck_LuckyCoin) p.hasLuck_LuckyCoin = true;
					}
				}
				InvalidateContext();
				return true;
			}
			case EquipCallBank4Refresh:
			{
				// UpdateEquips (pristine 13000-13008): the bank4 items that work in the void bag.
				for (int l = 0; l < p.bank4.maxItems; l++)
				{
					int type2 = p.bank4.item[l].type;
					if (type2 < 0 || type2 > ItemID.Count || ItemID.Sets.WorksInVoidBag[type2])
					{
						_refreshInfoAccsCs.Invoke(p, new object[] { type2 });
						_refreshMechanicalCs.Invoke(p, new object[] { type2 });
					}
				}
				InvalidateContext();
				return true;
			}
			case EquipCallMountUpdateAfterEquips:
				// mount.UpdateAfterEquips(this) (Mount.cs 2995).
				p.mount.UpdateAfterEquips(p);
				InvalidateContext();
				return true;
			case EquipCallDpsEndNow:
				// dpsEnd = DateTime.Now (pristine 13160).
				p.dpsEnd = System.DateTime.Now;
				return true;
			case EquipCallTileIsTorch:
				// TileID.Sets.Torches[createTile] (pristine 13154).
				SetBool(result, TileID.Sets.Torches[a1]);
				return true;
			case EquipCallSceneHasClock:
				// SceneMetrics.HasClock (pristine 13118).
				SetBool(result, Player.SceneMetrics.HasClock);
				return true;
			case EquipCallSpawnHallucinationBody:
			{
				// SpawnHallucination (pristine 14160-14175) after the native cooldown: a1 = the item row.
				Item item = ItemAtRow(p, a1, depth);
				if (item == null) return false;
				const float num = 500f;
				const int damage = 18;
				var candidates = new List<NPC>();
				for (int i = 0; i < Main.maxNPCs; i++)
				{
					NPC nPC = Main.npc[i];
					if (nPC.CanBeChasedBy(p) && !(p.Distance(nPC.Center) > num) && Collision.CanHitLine(p.position, p.width, p.height, nPC.position, nPC.width, nPC.height))
						candidates.Add(nPC);
				}
				if (candidates.Count != 0)
				{
					Projectile.RandomizeInsanityShadowFor(Main.rand.NextFromCollection(candidates), isHostile: false, out var spawnposition, out var spawnvelocity, out var ai, out var ai2);
					Projectile.NewProjectile(new EntitySource_ItemUse(p, item), spawnposition, spawnvelocity, 964, damage, 0f, p.whoAmI, ai, ai2);
				}
				InvalidateContext();
				return true;
			}
			case EquipCallIsAKite:
				// ItemID.Sets.IsAKite[accType] (pristine 12938).
				SetBool(result, ItemID.Sets.IsAKite[a1]);
				return true;
			default:
				return false;
		}
	}
}
