using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.Chat;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.Drawing;
using Terraria.GameContent.Events;
using Terraria.Localization;

namespace Terraria.PortDiag;

// ABI 30 update unit 7 `death` (plans/npc-update-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u7_death.rs. Ids 157000..=157999 (npc_unit_id(7, n)) only. The id table and
// the W_* / EF_* / SF_* / SC_* numbering are in the Rust module comment and constants.
internal static unsafe partial class NpcBridge
{
	private const int Unit7World = 157100, Unit7AnyNpcs = 157101, Unit7SlimeRainKill = 157102, Unit7RollLuck = 157103, Unit7WallDungeon = 157104,
		Unit7NewNpcHurt = 157105, Unit7SpawnOnPlayer = 157106, Unit7SpawnBoss = 157107, Unit7EventCleared = 157108, Unit7SetStatic = 157109,
		Unit7StaticCall = 157110, Unit7TowerDown = 157111, Unit7Dd2GoblinDeath = 157112, Unit7Dd2ShouldDrop = 157113, Unit7NewItem = 157114,
		Unit7FindFirstNpc = 157115, Unit7LavaCollision = 157116, Unit7SpawnWof = 157117, Unit7Broadcast = 157118, Unit7NerdySlime = 157119,
		Unit7WofBrickBox = 157120, Unit7BadgerHat = 157121, Unit7Celebrate = 157122, Unit7WereInteractions = 157123;

	private static FieldInfo _eocKilledToday, _wofKilledToday;

	static partial void PresentationUnit7(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		// Unit 7 has no presentation ids.
	}

	static partial void ServiceUnit7(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 157000 || id > 157999 || npc == null) return;
		int a1 = c.Ints[1], a2 = c.Ints[2], a3 = c.Ints[3], a4 = c.Ints[4];
		switch (id)
		{
			case Unit7World:
			{
				int bits = 0;
				if (NPC.downedSlimeKing) bits |= 1 << 0;
				if (NPC.downedPlantBoss) bits |= 1 << 1;
				if (a1 >= 0 && a1 < 255 && Main.player[a1] != null && Main.player[a1].ZoneDungeon) bits |= 1 << 2;
				if (Main.AnyPlayerReadyToFightKingSlime()) bits |= 1 << 3;
				if (DD2Event.Ongoing) bits |= 1 << 4;
				if (NPC.ShieldStrengthTowerSolar > 0) bits |= 1 << 5;
				if (NPC.ShieldStrengthTowerVortex > 0) bits |= 1 << 6;
				if (NPC.ShieldStrengthTowerNebula > 0) bits |= 1 << 7;
				if (NPC.ShieldStrengthTowerStardust > 0) bits |= 1 << 8;
				if (NPC.downedBoss2) bits |= 1 << 9;
				if (Main.isThereAWorldSurface) bits |= 1 << 10;
				if (WorldGen.Skyblock.lowTiles) bits |= 1 << 11;
				if (NPC.unlockedSlimeBlueSpawn) bits |= 1 << 12;
				if (NPC.downedMechBoss1) bits |= 1 << 13;
				if (NPC.downedMechBoss2) bits |= 1 << 14;
				if (NPC.downedMechBoss3) bits |= 1 << 15;
				if (NPC.downedClown) bits |= 1 << 16;
				if (SetAt(Main.slimeRainNPC, a2)) bits |= 1 << 17;
				result.IntValue = bits;
				handled = true;
				return;
			}
			case Unit7AnyNpcs: SetBool(ref result, NPC.AnyNPCs(a1)); handled = true; return;
			case Unit7SlimeRainKill:
				// DoDeathEvents_AdvanceSlimeRain after its condition: a1 = num, a2 = closest player, a3 = -num / 2.
				if (a2 < 0 || a2 > PlayerSlots) return;
				Main.slimeRainKillCount++;
				if (Main.slimeRainKillCount >= a1)
				{
					NPC.SpawnOnPlayer(a2, 50);
					Main.slimeRainKillCount = a3;
					InvalidateContext();
				}
				handled = true;
				return;
			case Unit7RollLuck:
				if (a1 < 0 || a1 > PlayerSlots || Main.player[a1] == null) return;
				result.IntValue = Main.player[a1].RollLuck(a2);
				handled = true;
				return;
			case Unit7WallDungeon:
			{
				bool wall = a1 >= 0 && a2 >= 0 && a1 < Main.maxTilesX && a2 < Main.maxTilesY && SetAt(Main.wallDungeon, Main.tile[a1, a2].wall);
				SetBool(ref result, wall);
				handled = true;
				return;
			}
			case Unit7NewNpcHurt:
				result.IntValue = NPC.NewNPC(npc.GetSpawnSource_NPCHurt(), a1, a2, a3);
				InvalidateContext();
				handled = true;
				return;
			case Unit7SpawnOnPlayer:
				if (a1 < 0 || a1 > PlayerSlots) return;
				NPC.SpawnOnPlayer(a1, a2);
				InvalidateContext();
				handled = true;
				return;
			case Unit7SpawnBoss:
				NPC.SpawnBoss(a1, a2, a3, a4);
				InvalidateContext();
				handled = true;
				return;
			case Unit7EventCleared:
				if (!Unit7EventFlagCleared(a1, a2, a3 != 0, out bool after)) return;
				SetBool(ref result, after);
				handled = true;
				return;
			case Unit7SetStatic:
			{
				bool v = a2 != 0;
				switch (a1)
				{
					case 0: NPC.downedClown = v; break;
					case 1: NPC.downedMechBossAny = v; break;
					case 2: NPC.LunarApocalypseIsUp = v; break;
					case 3: NPC.unlockedSlimeBlueSpawn = v; break;
					case 4: WorldGen.shadowOrbSmashed = v; break;
					case 5: WorldGen.spawnMeteor = v; break;
					default: return;
				}
				handled = true;
				return;
			}
			case Unit7StaticCall:
				switch (a1)
				{
					case 0: WorldGen.TriggerLunarApocalypse(); InvalidateContext(); break;
					case 1: WorldGen.StartHardmode(); break;
					case 2: Main.StopSlimeRain(); break;
					case 3: AchievementsHelper.NotifyProgressionEvent(a2); break;
					default: return;
				}
				handled = true;
				return;
			case Unit7TowerDown:
				switch (a1)
				{
					case 0: NPC.downedTowerSolar = true; NPC.TowerActiveSolar = false; break;
					case 1: NPC.downedTowerVortex = true; NPC.TowerActiveVortex = false; break;
					case 2: NPC.downedTowerNebula = true; NPC.TowerActiveNebula = false; break;
					case 3: NPC.downedTowerStardust = true; NPC.TowerActiveStardust = false; break;
					default: return;
				}
				WorldGen.UpdateLunarApocalypse();
				WorldGen.MessageLunarApocalypse();
				InvalidateContext();
				handled = true;
				return;
			case Unit7Dd2GoblinDeath: DD2Event.AnnounceGoblinDeath(npc); handled = true; return;
			case Unit7Dd2ShouldDrop: SetBool(ref result, DD2Event.ShouldDropCrystals()); handled = true; return;
			case Unit7NewItem:
				// a1 type, a2 stack, a3 count; a4 = 0 hitbox overload, 1 Center overload. GetItemSource_Loot() per item, as pristine.
				for (int k = 0; k < a3; k++)
				{
					if (a4 == 1) Item.NewItem(npc.GetItemSource_Loot(), npc.Center, a1, a2);
					else Item.NewItem(npc.GetItemSource_Loot(), (int)npc.position.X, (int)npc.position.Y, npc.width, npc.height, a1, a2);
				}
				handled = true;
				return;
			case Unit7FindFirstNpc: result.IntValue = NPC.FindFirstNPC(a1); handled = true; return;
			case Unit7LavaCollision: SetBool(ref result, Collision.LavaCollision(npc.position, npc.width, npc.height)); handled = true; return;
			case Unit7SpawnWof: NPC.SpawnWOF(new Vector2(c.Floats[0], c.Floats[1])); InvalidateContext(); handled = true; return;
			case Unit7Broadcast:
				if (a1 < 0 || a1 >= Lang.misc.Length) return;
				ChatHelper.BroadcastChatMessage(NetworkText.FromKey(Lang.misc[a1].Key), ChatColors.World);
				handled = true;
				return;
			case Unit7NerdySlime:
			{
				// ViolentlySpawnNerdySlime after the native NewNPC (a1) and NextFloatDirection draw.
				if (a1 < 0 || a1 > Main.maxNPCs || Main.npc[a1] == null) return;
				NPC obj = Main.npc[a1];
				Vector2 movementVector = (obj.velocity = new Vector2(c.Floats[0], c.Floats[1]));
				obj.netUpdate = true;
				WorldGen.CheckAchievement_RealEstateAndTownSlimes();
				ParticleOrchestrator.BroadcastParticleSpawn(ParticleOrchestraType.TownSlimeTransform, new ParticleOrchestraSettings
				{
					PositionInWorld = new Vector2(c.Floats[2], c.Floats[3]),
					MovementVector = movementVector,
					UniqueInfoPiece = 0
				});
				InvalidateContext();
				handled = true;
				return;
			}
			case Unit7WofBrickBox:
				Unit7BrickBox(a1, a2, a3);
				handled = true;
				return;
			case Unit7BadgerHat:
				Unit7BadgerHatTime(npc, a1);
				handled = true;
				return;
			case Unit7Celebrate:
				CallVoid(npc, "DoDeathEvents_CelebrateBossDeath");
				handled = true;
				return;
			case Unit7WereInteractions: SetBool(ref result, npc.GetWereThereAnyInteractions()); handled = true; return;
		}
	}

	/// SetEventFlagCleared(ref flag, gameEventId) on the static the Rust EF_* id names (21 = the WoF's local eventFlag).
	private static bool Unit7EventFlagCleared(int flag, int gameEventId, bool local, out bool after)
	{
		after = false;
		switch (flag)
		{
			case 0: NPC.SetEventFlagCleared(ref NPC.downedHalloweenKing, gameEventId); after = NPC.downedHalloweenKing; return true;
			case 1: NPC.SetEventFlagCleared(ref NPC.downedHalloweenTree, gameEventId); after = NPC.downedHalloweenTree; return true;
			case 2: NPC.SetEventFlagCleared(ref NPC.downedChristmasTree, gameEventId); after = NPC.downedChristmasTree; return true;
			case 3: NPC.SetEventFlagCleared(ref NPC.downedChristmasIceQueen, gameEventId); after = NPC.downedChristmasIceQueen; return true;
			case 4: NPC.SetEventFlagCleared(ref NPC.downedChristmasSantank, gameEventId); after = NPC.downedChristmasSantank; return true;
			case 5: NPC.SetEventFlagCleared(ref NPC.downedGolemBoss, gameEventId); after = NPC.downedGolemBoss; return true;
			case 6: NPC.SetEventFlagCleared(ref NPC.downedFishron, gameEventId); after = NPC.downedFishron; return true;
			case 7: NPC.SetEventFlagCleared(ref NPC.downedEmpressOfLight, gameEventId); after = NPC.downedEmpressOfLight; return true;
			case 8: NPC.SetEventFlagCleared(ref NPC.downedDeerclops, gameEventId); after = NPC.downedDeerclops; return true;
			case 9: NPC.SetEventFlagCleared(ref NPC.downedQueenSlime, gameEventId); after = NPC.downedQueenSlime; return true;
			case 10: NPC.SetEventFlagCleared(ref NPC.downedQueenBee, gameEventId); after = NPC.downedQueenBee; return true;
			case 11: NPC.SetEventFlagCleared(ref NPC.downedAncientCultist, gameEventId); after = NPC.downedAncientCultist; return true;
			case 12: NPC.SetEventFlagCleared(ref NPC.downedMoonlord, gameEventId); after = NPC.downedMoonlord; return true;
			case 13: NPC.SetEventFlagCleared(ref NPC.downedSlimeKing, gameEventId); after = NPC.downedSlimeKing; return true;
			case 14: NPC.SetEventFlagCleared(ref NPC.downedMechBoss2, gameEventId); after = NPC.downedMechBoss2; return true;
			case 15: NPC.SetEventFlagCleared(ref NPC.downedPlantBoss, gameEventId); after = NPC.downedPlantBoss; return true;
			case 16: NPC.SetEventFlagCleared(ref NPC.downedBoss1, gameEventId); after = NPC.downedBoss1; return true;
			case 17: NPC.SetEventFlagCleared(ref NPC.downedBoss2, gameEventId); after = NPC.downedBoss2; return true;
			case 18: NPC.SetEventFlagCleared(ref NPC.downedBoss3, gameEventId); after = NPC.downedBoss3; return true;
			case 19: NPC.SetEventFlagCleared(ref NPC.downedMechBoss3, gameEventId); after = NPC.downedMechBoss3; return true;
			case 20: NPC.SetEventFlagCleared(ref NPC.downedMechBoss1, gameEventId); after = NPC.downedMechBoss1; return true;
			case 21: NPC.SetEventFlagCleared(ref local, gameEventId); after = local; return true;
			default: return false;
		}
	}

	/// CreateBrickBoxForWallOfFlesh's tile loop (pristine NPC.cs 80005); the bounds come from Rust. Tiles outside the
	/// world are skipped (pristine would throw).
	private static void Unit7BrickBox(int num, int num2, int num3)
	{
		for (int i = num - num3; i <= num + num3; i++)
		{
			for (int j = num2 - num3; j <= num2 + num3; j++)
			{
				if (i < 0 || j < 0 || i >= Main.maxTilesX || j >= Main.maxTilesY) continue;
				if ((i == num - num3 || i == num + num3 || j == num2 - num3 || j == num2 + num3) && !Main.tile[i, j].active())
				{
					Main.tile[i, j].type = (ushort)(WorldGen.crimson ? 347 : 140);
					Main.tile[i, j].active(active: true);
				}
				Main.tile[i, j].lava(lava: false);
				Main.tile[i, j].liquid = 0;
				if (Main.netMode == 2) NetMessage.SendTileSquare(-1, i, j);
				else WorldGen.SquareTileFrame(i, j);
			}
		}
	}

	/// The end of DoDeathEvents_DropBossPotionsAndHearts: EoCKilledToday / WoFKilledToday are private statics.
	private static void Unit7BadgerHatTime(NPC npc, int type)
	{
		if (_eocKilledToday == null) _eocKilledToday = typeof(NPC).GetField("EoCKilledToday", BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public);
		if (_wofKilledToday == null) _wofKilledToday = typeof(NPC).GetField("WoFKilledToday", BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public);
		if (_eocKilledToday == null || _wofKilledToday == null) return;
		if (type == 4) _eocKilledToday.SetValue(null, true);
		else if (type == 113) _wofKilledToday.SetValue(null, true);
		if ((bool)_eocKilledToday.GetValue(null) && (bool)_wofKilledToday.GetValue(null))
		{
			NPC.ResetBadgerHatTime();
			Item.NewItem(npc.GetItemSource_Loot(), (int)npc.position.X, (int)npc.position.Y, npc.width, npc.height, 5004);
		}
	}
}
