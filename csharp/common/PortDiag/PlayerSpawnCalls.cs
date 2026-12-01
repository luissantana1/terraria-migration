using System;
using System.Collections.Generic;
using System.Reflection;
using Microsoft.Xna.Framework;
using ReLogic.Utilities;
using Terraria;
using Terraria.Audio;
using Terraria.Chat;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.Drawing;
using Terraria.ID;
using Terraria.IO;
using Terraria.Localization;
using Terraria.Net;
using Terraria.Utilities;
using Terraria.Graphics.Shaders;

namespace Terraria.PortDiag;

// ABI 35 unit 39 (spawn) CALLs 784..804 (plans/58, plans/player-abi35-brief.md). The native bodies are in
// rust/crates/terraria_rs/src/player/u39_spawn.rs. Each CALL runs one managed statement or statement group of pristine Spawn,
// FindSpawn, RemoveSpawn, ChangeSpawn or a helper, on the real Player, in pristine order. The spawn list is managed statics.
// Reflection reaches the private members of Player.
internal static class SpawnCall
{
	internal const int SpawnPre = 784;
	internal const int SpawnOwnerCamera = 785;
	internal const int SpawnFind = 786;
	internal const int SpawnCheck = 787;
	internal const int SpawnNet12 = 788;
	internal const int SpawnResets = 789;
	internal const int SpawnUnbreakableScan = 790;
	internal const int SpawnSpectatePos = 791;
	internal const int SpawnWorldTile = 792;
	internal const int SpawnTeamTile = 793;
	internal const int SpawnForceClear = 794;
	internal const int SpawnFallReset = 795;
	internal const int SpawnShadows = 796;
	internal const int SpawnNpcChatCorner = 797;
	internal const int SpawnCameraTransition = 798;
	internal const int SpawnAutoFinch = 799;
	internal const int SpawnIntoWorld = 800;
	internal const int SpawnMinionsRestore = 801;
	internal const int SpawnPlayerConnect = 802;
	internal const int SpawnRemoveList = 803;
	internal const int SpawnChangeList = 804;
}

internal static unsafe partial class PlayerBridge
{
	internal const int SpawnCallFirst = 784, SpawnCallLast = 804;

	private static readonly MethodInfo _adjustRespawn = typeof(Player).GetMethod("AdjustRespawnTimerForWorldJoining", BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _spawnGetWorld = typeof(Player).GetMethod("Spawn_GetPositionAtWorldSpawn", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _spawnGetAt = typeof(Player).GetMethod("Spawn_GetPositionAtSpawn", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _spawnIsValid = typeof(Player).GetMethod("Spawn_IsAreaValidSpawn", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _unbreakableScan = typeof(Player).GetMethod("DoUnbreakableWallScan", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _biomesFade = typeof(Player).GetMethod("UpdateBiomesIfMovedEnoughForBlackFade", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _processRefunds = typeof(Player).GetMethod("ProcessPendingRefunds", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _autoFinch = typeof(Player).GetMethod("AutoFinchStaff", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly FieldInfo _minionRespawnerField = typeof(Player).GetField("_localMinionRespawner", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);

	private static bool ExecuteSpawnCall(Player p, int id, ref NativeNpcCommand c, NativePlayerHostResult* result)
	{
		int a1 = c.Ints[1], a2 = c.Ints[2];
		switch (id)
		{
			case SpawnCall.SpawnPre:
			{
				// Main.LocalPlayer.creativeInterface = false; the funkytown cooldown; SpawningIntoWorld: the bestiary kill and the
				// dead check (AdjustRespawnTimerForWorldJoining; the flag is native).
				Main.LocalPlayer.creativeInterface = false;
				p._funkytownAchievementCheckCooldown = 100;
				if (a1 == (int)PlayerSpawnContext.SpawningIntoWorld)
				{
					if (Main.netMode == 0 && p.unlockedBiomeTorches)
					{
						NPC nPC = new NPC();
						nPC.SetDefaults(664);
						Main.BestiaryTracker.Kills.RegisterKill(nPC);
					}
					if (p.dead)
					{
						_adjustRespawn.Invoke(null, new object[] { p });
					}
				}
				InvalidateContext();
				return true;
			}
			case SpawnCall.SpawnOwnerCamera:
				if (Main.myPlayer == p.whoAmI)
				{
					Main.cameraX = 0f;
					Main.cameraY = 0f;
					if (Main.mapTime < 5)
					{
						Main.mapTime = 5;
					}
					Main.instantBGTransitionCounter = 10;
				}
				return true;
			case SpawnCall.SpawnFind:
			{
				// FindSpawn's lookup over the spawn list (pristine 55380-55397): 1 found, 2 an empty slot first, 0 unchanged.
				result->Ints[0] = 0;
				for (int i = 0; i < 200; i++)
				{
					if (p.spN[i] == null)
					{
						result->Ints[0] = 2;
						break;
					}
					if (p.spN[i] == Main.worldName && p.spI[i] == Main.worldID)
					{
						result->Ints[0] = 1;
						result->Ints[1] = p.spX[i];
						result->Ints[2] = p.spY[i];
						break;
					}
				}
				result->IntValue = result->Ints[0];
				return true;
			}
			case SpawnCall.SpawnCheck:
			{
				// if (!CheckSpawn(SpawnX, SpawnY)) ...: the static room check (messages included); owner: Main.maxQ = true.
				bool ok = Player.CheckSpawn(a1, a2);
				if (Main.myPlayer == p.whoAmI)
				{
					Main.maxQ = true;
				}
				SetBool(result, ok);
				InvalidateContext();
				return true;
			}
			case SpawnCall.SpawnNet12:
				if (Main.netMode == 1 && Main.myPlayer == p.whoAmI)
				{
					NetMessage.SendData(12, -1, -1, null, Main.myPlayer, a1);
				}
				return true;
			case SpawnCall.SpawnResets:
				p.rabbitOrderFrame.Reset();
				p.DamageTracker.Reset();
				InvalidateContext();
				return true;
			case SpawnCall.SpawnUnbreakableScan:
				_unbreakableScan.Invoke(p, new object[] { false });
				InvalidateContext();
				return true;
			case SpawnCall.SpawnSpectatePos:
				result->Ints[0] = Main.teamBasedSpawnsSeed ? 1 : 0;
				result->Floats[0] = p.SpectatingCameraPosition.X;
				result->Floats[1] = p.SpectatingCameraPosition.Y;
				return true;
			case SpawnCall.SpawnWorldTile:
			{
				// Spawn_SetPositionAtWorldSpawn's resolution (pristine 38165-38174): floorX/Y from Main.spawnTile.
				int floorX = Main.spawnTileX;
				int floorY = Main.spawnTileY;
				object[] args = { floorX, floorY };
				bool flag = (bool)_spawnGetWorld.Invoke(p, args);
				floorX = (int)args[0];
				floorY = (int)args[1];
				bool valid = !flag || (bool)_spawnIsValid.Invoke(p, new object[] { floorX, floorY });
				result->Ints[0] = floorX;
				result->Ints[1] = floorY;
				result->Ints[2] = flag ? 1 : 0;
				result->Ints[3] = valid ? 1 : 0;
				return true;
			}
			case SpawnCall.SpawnTeamTile:
			{
				// Spawn_SetPositionAtTeamSpawn (pristine 38352-38369): nothing unless the team seed is on and the team has a point.
				result->Ints[0] = 0;
				if (!Main.teamBasedSpawnsSeed) return true;
				Point spawnPoint = Point.Zero;
				if (ExtraSpawnPointManager.TryGetExtraSpawnPointForTeam(p.team, out spawnPoint))
				{
					object[] args = { spawnPoint.X, spawnPoint.Y, spawnPoint.X, spawnPoint.Y };
					bool flag = (bool)_spawnGetAt.Invoke(p, args);
					int floorX = (int)args[2];
					int floorY = (int)args[3];
					bool valid = !flag || (bool)_spawnIsValid.Invoke(p, new object[] { floorX, floorY });
					result->Ints[0] = 1;
					result->Ints[1] = floorX;
					result->Ints[2] = floorY;
					result->Ints[3] = flag ? 1 : 0;
					result->Ints[4] = valid ? 1 : 0;
				}
				return true;
			}
			case SpawnCall.SpawnForceClear:
				SpawnForceClearArea(a1, a2);
				InvalidateContext();
				return true;
			case SpawnCall.SpawnFallReset:
				p.ResetFallDamage();
				InvalidateContext();
				return true;
			case SpawnCall.SpawnShadows:
				p.ResetAdvancedShadows();
				for (int i = 0; i < 3; i++)
				{
					p.UpdateSocialShadow();
				}
				InvalidateContext();
				return true;
			case SpawnCall.SpawnNpcChatCorner:
				if (Main.myPlayer == p.whoAmI)
				{
					Main.npcChatCornerItem = 0;
				}
				return true;
			case SpawnCall.SpawnCameraTransition:
			{
				Vector2 pos = new Vector2(c.Floats[0], c.Floats[1]);
				if (Main.myPlayer == p.whoAmI)
				{
					Main.StartCameraTransitionForPlayerTeleport(pos, 0.1f, 0);
					_biomesFade.Invoke(p, new object[] { pos });
					if (Main.netMode == 1 && a1 == (int)PlayerSpawnContext.SpawningIntoWorld)
					{
						Netplay.AddCurrentServerToRecentList();
					}
				}
				InvalidateContext();
				return true;
			}
			case SpawnCall.SpawnAutoFinch:
				if (Main.myPlayer == p.whoAmI)
				{
					_autoFinch.Invoke(p, null);
					InvalidateContext();
				}
				return true;
			case SpawnCall.SpawnIntoWorld:
				if (Main.myPlayer == p.whoAmI)
				{
					// pristine 37979-37991: the world entry (the release, the items, the golf state, the play timer, the samples).
					Main.ReleaseHostAndPlayProcess();
					p.RefreshItems();
					p.SetPlayerDataToOutOfClassFields();
					_processRefunds.Invoke(p, null);
					Main.LocalGolfState.SetScoreTime();
					Main.ActivePlayerFileData.StartPlayTimer();
					ContentSamples.FixItemsUsingPlayerColours();
					Player.Hooks.EnterWorld(p.whoAmI);
					InvalidateContext();
				}
				return true;
			case SpawnCall.SpawnMinionsRestore:
				if (Main.myPlayer == p.whoAmI)
				{
					object respawner = _minionRespawnerField.GetValue(p);
					respawner.GetType().GetMethod("RestoreMinionsFor").Invoke(respawner, new object[] { p });
					InvalidateContext();
				}
				return true;
			case SpawnCall.SpawnPlayerConnect:
				Player.Hooks.PlayerConnect(p.whoAmI);
				InvalidateContext();
				return true;
			case SpawnCall.SpawnRemoveList:
				RemoveSpawnFromList(p);
				return true;
			case SpawnCall.SpawnChangeList:
				ChangeSpawnInList(p, a1, a2);
				return true;
			default:
				return false;
		}
	}

	/// RemoveSpawn's list part (pristine 55399-55421): the world's entry leaves the list.
	private static void RemoveSpawnFromList(Player p)
	{
		for (int i = 0; i < 200 && p.spN[i] != null; i++)
		{
			if (p.spN[i] == Main.worldName && p.spI[i] == Main.worldID)
			{
				for (int j = i; j < 199; j++)
				{
					p.spN[j] = p.spN[j + 1];
					p.spI[j] = p.spI[j + 1];
					p.spX[j] = p.spX[j + 1];
					p.spY[j] = p.spY[j + 1];
				}
				p.spN[199] = null;
				p.spI[199] = 0;
				p.spX[199] = 0;
				p.spY[199] = 0;
				break;
			}
		}
	}

	/// ChangeSpawn's list part (pristine 55423-55458): the world's entry moves to the front (or a new one is added there).
	private static void ChangeSpawnInList(Player p, int x, int y)
	{
		for (int i = 0; i < 200 && p.spN[i] != null; i++)
		{
			if (p.spN[i] == Main.worldName && p.spI[i] == Main.worldID)
			{
				for (int num = i; num > 0; num--)
				{
					p.spN[num] = p.spN[num - 1];
					p.spI[num] = p.spI[num - 1];
					p.spX[num] = p.spX[num - 1];
					p.spY[num] = p.spY[num - 1];
				}
				p.spN[0] = Main.worldName;
				p.spI[0] = Main.worldID;
				p.spX[0] = x;
				p.spY[0] = y;
				return;
			}
		}
		for (int num2 = 199; num2 > 0; num2--)
		{
			if (p.spN[num2 - 1] != null)
			{
				p.spN[num2] = p.spN[num2 - 1];
				p.spI[num2] = p.spI[num2 - 1];
				p.spX[num2] = p.spX[num2 - 1];
				p.spY[num2] = p.spY[num2 - 1];
			}
		}
		p.spN[0] = Main.worldName;
		p.spI[0] = Main.worldID;
		p.spX[0] = x;
		p.spY[0] = y;
	}

	/// Spawn_ForceClearArea (pristine 38273-38294): the solid tiles above the floor are killed and the liquids cleared.
	private static void SpawnForceClearArea(int floorX, int floorY)
	{
		for (int i = floorX - 1; i < floorX + 2; i++)
		{
			for (int j = floorY - 3; j < floorY; j++)
			{
				if (WorldGen.InWorld(i, j) && Main.tile[i, j] != null)
				{
					if (Main.tile[i, j].nactive() && Main.tileSolid[Main.tile[i, j].type] && !Main.tileSolidTop[Main.tile[i, j].type])
					{
						WorldGen.KillTile(i, j);
					}
					if (Main.tile[i, j].liquid > 0)
					{
						Main.tile[i, j].lava(lava: false);
						Main.tile[i, j].liquid = 0;
						WorldGen.SquareTileFrame(i, j);
					}
				}
			}
		}
	}
}
