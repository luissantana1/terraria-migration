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
	internal const int EquipCallTeamPlayerInfo = 704, EquipCallBank4Item = 641, EquipCallMountUpdateAfterEquips = 642,
		EquipCallDpsEndNow = 643, EquipCallTileIsTorch = 644, EquipCallSceneHasClock = 645,
		EquipCallSpawnHallucinationBody = 646, EquipCallIsAKite = 647, EquipCallBank4Count = 677;


	private static bool ExecuteEquipCall(Player p, int id, ref NativeNpcCommand c, NativePlayerHostResult* result, int depth)
	{
		int a1 = c.Ints[1];
		switch (id)
		{
			case EquipCallTeamPlayerInfo:
			{
				// The teammate answer for player a1 (pristine 12741-12814): the candidate test, the accessory values and the centre.
				Player o = Main.player[a1];
				bool candidate = a1 != p.whoAmI && o.active && !o.dead && o.team == p.team && o.team != 0;
				result->IntValue = candidate ? 1 : 0;
				if (!candidate) return true;
				result->Ints[0] = o.accWatch;
				result->Ints[1] = o.accCompass;
				result->Ints[2] = o.accDepthMeter;
				int f = 0;
				if (o.accFishFinder) f |= 1 << 0;
				if (o.accWeatherRadio) f |= 1 << 1;
				if (o.accThirdEye) f |= 1 << 2;
				if (o.accJarOfSouls) f |= 1 << 3;
				if (o.accCalendar) f |= 1 << 4;
				if (o.accStopwatch) f |= 1 << 5;
				if (o.accOreFinder) f |= 1 << 6;
				if (o.accCritterGuide) f |= 1 << 7;
				if (o.accDreamCatcher) f |= 1 << 8;
				if (o.hasLuck_LuckyHorseshoe) f |= 1 << 9;
				if (o.hasLuck_LuckyCoin) f |= 1 << 10;
				result->Ints[3] = f;
				result->Floats[0] = o.Center.X;
				result->Floats[1] = o.Center.Y;
				return true;
			}
			case EquipCallBank4Item:
			{
				// bank4.item[a1].type (pristine 13000-13008): the type, and whether the loop refreshes it (type < 0, type > ItemID.Count or
				// ItemID.Sets.WorksInVoidBag[type]). The refresh helpers are native in unit 30.
				int type2 = p.bank4.item[a1].type;
				result->IntValue = type2;
				SetBool(result, type2 < 0 || type2 > ItemID.Count || ItemID.Sets.WorksInVoidBag[type2]);
				return true;
			}
			case EquipCallBank4Count:
				result->IntValue = p.bank4.maxItems;
				return true;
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
