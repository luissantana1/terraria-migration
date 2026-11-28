using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.Drawing;
using Terraria.GameContent.Events;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 7 (town NPCs, critters, pets, slimes): the host half of rust/crates/terraria_rs/src/npc/ai_007.rs
// (ids 700..=799; the table is in that file's module comment). Every body is the pristine NPC.AI_007_TownEntities code
// for that spot with `this` as `npc`; the pristine private helpers are called by reflection so they stay the game's own.
// Main.rand draws inside these bodies happen here, in pristine order.
internal static unsafe partial class NpcBridge
{
	private const int Style7First = 700, Style7Last = 799;

	// num2 (the town NPC damage multiplier) from this tick's prelude, per NPC slot; the shot services read it.
	private static readonly float[] _style7Num2 = new float[NpcSlots + 1];

	private static MethodInfo _s7FindRest, _s7TrySit, _s7TeleportHome, _s7WalkPrediction, _s7ShimmerLand, _s7SavedStates, _s7RepeatedBuff;
	private static FieldInfo _s7Gravity;

	private static MethodInfo Style7Method(ref MethodInfo cache, string name)
	{
		if (cache == null) cache = typeof(NPC).GetMethod(name, BindingFlags.Instance | BindingFlags.NonPublic);
		return cache;
	}

	private static float Style7Num2(NPC npc) => npc.whoAmI >= 0 && npc.whoAmI <= NpcSlots ? _style7Num2[npc.whoAmI] : 1f;

	// The top of AI_007_TownEntities up to `dontTakeDamage = false`, except the 148/149 localAI[0] draw (native; those
	// types never take the Transform branch).
	private static void Style7Prelude(NPC npc, ref NativeNpcHostResult result)
	{
		NPC.ShimmeredTownNPCs[npc.type] = npc.IsShimmerVariant;
		if (npc.type == 441 && npc.GivenName == "Andrew")
		{
			npc.defDefense = 200;
		}
		if (Main.onlyShimmerOceanWorlds && npc.type == 680 && npc.GivenName == "Slimefors")
		{
			npc.life = npc.lifeMax;
			npc.defDefense = 99999;
		}
		bool flag = Main.raining;
		if (!Main.dayTime) flag = true;
		if (Main.eclipse) flag = true;
		if (Main.slimeRain) flag = true;
		if (Main.IsItStorming && (double)(npc.position.Y / 16f) < Main.worldSurface) flag = true;
		float num2 = 1f;
		if (Main.masterMode) npc.defense = (npc.dryadWard ? (npc.defDefense + 20) : npc.defDefense);
		else if (Main.expertMode) npc.defense = (npc.dryadWard ? (npc.defDefense + 15) : npc.defDefense);
		else npc.defense = (npc.dryadWard ? (npc.defDefense + 10) : npc.defDefense);
		float num3 = 2f;
		bool flag2 = false;
		if (npc.isLikeATownNPC)
		{
			bool flag3 = npc.life == npc.lifeMax;
			npc.lifeMax = npc.defLifeMax;
			if (NPC.combatBookWasUsed)
			{
				npc.lifeMax += 250;
				num3 *= 0.8f;
				num2 += 0.25f;
				npc.defense += 8;
			}
			if (NPC.combatBookVolumeTwoWasUsed)
			{
				npc.lifeMax += 250;
				num3 *= 0.8f;
				num2 += 0.25f;
				npc.defense += 8;
			}
			if ((npc.lifeMax > npc.defLifeMax) & flag3) npc.life = npc.lifeMax;
			Style7Boss(NPC.downedSlimeKing, 0.05f, 2, ref num2, ref num3, npc);
			Style7Boss(NPC.downedBoss1, 0.05f, 2, ref num2, ref num3, npc);
			Style7Boss(NPC.downedDeerclops, 0.1f, 3, ref num2, ref num3, npc);
			Style7Boss(NPC.downedBoss2, 0.1f, 3, ref num2, ref num3, npc);
			Style7Boss(NPC.downedBoss3, 0.1f, 3, ref num2, ref num3, npc);
			Style7Boss(NPC.downedQueenBee, 0.1f, 3, ref num2, ref num3, npc);
			Style7Boss(Main.hardMode, 0.4f, 12, ref num2, ref num3, npc);
			Style7Boss(NPC.downedQueenSlime, 0.15f, 6, ref num2, ref num3, npc);
			Style7Boss(NPC.downedMechBoss1, 0.15f, 6, ref num2, ref num3, npc);
			Style7Boss(NPC.downedMechBoss2, 0.15f, 6, ref num2, ref num3, npc);
			Style7Boss(NPC.downedMechBoss3, 0.15f, 6, ref num2, ref num3, npc);
			Style7Boss(NPC.downedPlantBoss, 0.15f, 8, ref num2, ref num3, npc);
			Style7Boss(NPC.downedEmpressOfLight, 0.15f, 8, ref num2, ref num3, npc);
			Style7Boss(NPC.downedFishron, 0.15f, 8, ref num2, ref num3, npc);
			Style7Boss(NPC.downedGolemBoss, 0.15f, 8, ref num2, ref num3, npc);
			Style7Boss(NPC.downedAncientCultist, 0.15f, 20, ref num2, ref num3, npc);
			if (Main.infectedSeed && npc.type == 20)
			{
				flag2 = true;
				npc.life = npc.lifeMax;
				npc.defDefense = 99999;
				npc.immortal = true;
			}
			if (Main.netMode != 1 && WorldGen.Skyblock.lowTiles)
			{
				if (num3 > 1f) num3 = (num3 + 1f) / 2f;
				num2 += 0.5f;
			}
			if (npc.type == 209) num3 /= 3f;
			if (npc.tipsy)
			{
				npc.defense = (int)((double)npc.defense * 1.1);
				num2 *= 1.1f;
				num3 *= 0.9f;
			}
		}
		if (npc.whoAmI >= 0 && npc.whoAmI <= NpcSlots) _style7Num2[npc.whoAmI] = num2;
		if (npc.type == 142 && Main.netMode != 1 && !Main.xMas)
		{
			npc.StrikeNPCNoInteraction(9999, 0f, 0);
		}
		if (npc.type == 124)
		{
			int num4 = NPC.lazyNPCOwnedProjectileSearchArray[npc.whoAmI];
			bool flag4 = false;
			if (Main.projectile.IndexInRange(num4))
			{
				Projectile projectile = Main.projectile[num4];
				if (projectile.active && projectile.type == 582 && projectile.ai[1] == (float)npc.whoAmI) flag4 = true;
			}
			npc.localAI[0] = flag4.ToInt();
		}
		int bits = (flag ? 1 : 0) | (flag2 ? 2 : 0) | (BirthdayParty.PartyIsUp ? 8 : 0);
		if ((npc.type == 362 || npc.type == 364 || npc.type == 602 || npc.type == 608) && Main.netMode != 1 && (npc.velocity.Y > 4f || npc.velocity.Y < -4f || npc.wet))
		{
			npc.Transform(npc.type + 1);
			result.IntValue = bits | 4;
			result.FloatValue = num3;
			return;
		}
		Style7Method(ref _s7SavedStates, "AI_007_TownEntities_UpdateSavedStates").Invoke(npc, null);
		result.IntValue = bits;
		result.FloatValue = num3;
	}

	private static void Style7Boss(bool downed, float add, int def, ref float num2, ref float num3, NPC npc)
	{
		if (!downed) return;
		num3 *= 0.985f;
		num2 += add;
		npc.defense += def;
	}

	static partial void PresentationStyle7(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < Style7First || id > Style7Last) return;
		switch (id)
		{
			case 700: // shimmer light and dust
			{
				float num5 = c.Floats[0];
				Rectangle hitbox = npc.Hitbox;
				hitbox.Y += 20;
				hitbox.Height -= 20;
				Lighting.AddLight(npc.Center, Main.hslToRgb((float)Main.timeForVisualEffects / 360f % 1f, 0.6f, 0.65f).ToVector3() * Utils.Remap(npc.ai[1], 30f, 90f, 0f, 0.7f));
				if (c.Ints[1] != 0)
				{
					Dust.NewDustPerfect(Main.rand.NextVector2FromRectangle(hitbox) + Main.rand.NextVector2Circular(8f, 0f) + new Vector2(0f, 4f), 309, new Vector2(0f, -2f).RotatedBy(num5 * (MathF.PI * 2f) * 0.11f), 0, default(Color), 1.7f - Math.Abs(num5) * 1.3f);
				}
				break;
			}
			case 701: // shimmer particles
				for (int i = 0; i < 3; i++)
				{
					Vector2 vector = Main.rand.NextVector2FromRectangle(npc.Hitbox);
					ParticleOrchestrator.RequestParticleSpawn(clientOnly: true, ParticleOrchestraType.ShimmerBlock, new ParticleOrchestraSettings
					{
						PositionInWorld = vector,
						MovementVector = npc.DirectionTo(vector).RotatedBy(MathF.PI * 9f / 20f * (float)(Main.rand.Next(2) * 2 - 1)) * Main.rand.NextFloat()
					});
				}
				break;
			case 702: // magic aura light
			{
				Vector3 vector6 = npc.GetMagicAuraColor().ToVector3() * c.Floats[0];
				Lighting.AddLight(npc.Center, vector6.X, vector6.Y, vector6.Z);
				break;
			}
			case 703: // per-type lights
				if (npc.type == 681)
				{
					float R = 0f;
					float G = 0f;
					float B = 0f;
					TorchID.TorchColor(23, out R, out G, out B);
					float num134 = 0.35f;
					R *= num134;
					G *= num134;
					B *= num134;
					Lighting.AddLight(npc.Center, R, G, B);
				}
				if (npc.type == 683 || npc.type == 687)
				{
					float num135 = Utils.WrappedLerp(0.75f, 1f, (float)Main.timeForVisualEffects % 120f / 120f);
					Lighting.AddLight(npc.Center, 0.25f * num135, 0.25f * num135, 0.1f * num135);
				}
				break;
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle7(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < Style7First || id > Style7Last) return;
		switch (id)
		{
			case 700:
				Style7Prelude(npc, ref result);
				break;
			case 701:
				npc.UpdateHomeTileState(c.Ints[1] != 0, c.Ints[2], c.Ints[3]);
				break;
			case 702:
				Style7Setup(npc, ref c, ref result);
				break;
			case 703:
				npc.HitEffect();
				if (npc.type == 37 || npc.type == 54) SoundEngine.PlaySound(15, (int)npc.position.X, (int)npc.position.Y, 0);
				break;
			case 704:
				npc.UpdateHomeTileState(homeless: false, Main.dungeonX, Main.dungeonY);
				result.BoolValue = B(NPC.downedBoss3);
				break;
			case 705:
			{
				int num9 = Player.FindClosest(npc.position, npc.width, npc.height);
				result.BoolValue = B(Collision.CanHit(npc, Main.player[num9]) && (Main.player[num9].RollOnlyBadLuckExtreme(3000) == 0 || Main.player[num9].IsThisCenx()));
				break;
			}
			case 706:
				Style7Method(ref _s7RepeatedBuff, "TryAddingRepeatedBuff").Invoke(npc, new object[] { 120, 180, 10 });
				break;
			case 707:
				Style7Method(ref _s7TeleportHome, "AI_007_TownEntities_TeleportToHome").Invoke(npc, new object[] { c.Ints[1], c.Ints[2] });
				break;
			case 708:
				Style7Danger(npc, ref c, ref result);
				break;
			case 709:
			{
				object[] args = { c.Ints[1], c.Ints[2], (c.Ints[3] & 1) != 0, (c.Ints[3] & 2) != 0, c.Ints[4], c.Ints[5], false, false };
				Style7Method(ref _s7WalkPrediction, "AI_007_TownEntities_GetWalkPrediction").Invoke(npc, args);
				int v = ((bool)args[6] ? 1 : 0) | ((bool)args[7] ? 2 : 0);
				if ((c.Ints[3] & 4) != 0 && Collision.DrownCollision(npc.position, npc.width, npc.height, 1f, includeSlopes: true)) v |= 4;
				result.IntValue = v;
				break;
			}
			case 710:
			{
				int i = c.Ints[1];
				if (i < 0 || i >= Main.npc.Length) return;
				NPC nPC = Main.npc[i];
				if (nPC.active)
				{
					nPC.ai[0] = 1f;
					nPC.ai[1] = 120 + Main.rand.Next(120);
					nPC.ai[2] = 0f;
					nPC.localAI[3] = 0f;
					nPC.direction = c.Ints[2];
					nPC.netUpdate = true;
				}
				break;
			}
			case 711:
				Style7Method(ref _s7TrySit, "AI_007_TryForcingSitting").Invoke(npc, new object[] { c.Ints[1], c.Ints[2] });
				break;
			case 712:
				result.BoolValue = B(Collision.DrownCollision(npc.position, npc.width, npc.height, 1f, includeSlopes: true));
				break;
			case 713:
				Style7CloseDoor(npc);
				break;
			case 714:
				result.BoolValue = B(Style7OpenDoor(npc, c.Ints[1], c.Ints[2]));
				break;
			case 715:
				if (_s7Gravity == null) _s7Gravity = typeof(NPC).GetField("gravity", BindingFlags.Static | BindingFlags.NonPublic);
				result.FloatValue = (float)_s7Gravity.GetValue(null);
				break;
			case 716:
				Main.sittingManager.AddNPC(npc.whoAmI, new Point(c.Ints[1], c.Ints[2]));
				break;
			case 717:
			{
				int num39 = c.Ints[1];
				result.BoolValue = B(num39 < 0 || num39 > 255 || !Main.player[num39].CanBeTalkedTo || Main.player[num39].Distance(npc.Center) > 200f || !Collision.CanHitLine(npc.Top, 0, 0, Main.player[num39].Top, 0, 0));
				break;
			}
			case 718:
				Style7FireThrow(npc, ref c);
				break;
			case 719:
				Style7FireShoot(npc, ref c);
				break;
			case 720:
				Style7FireHeal(npc);
				break;
			case 721:
				Style7FireMagic(npc, ref c);
				break;
			case 722:
				Style7Swing(npc, ref c);
				break;
			case 723:
			{
				int num14 = c.Ints[1], num15 = c.Ints[2], num16 = c.Ints[3];
				int num87 = ((num14 == 1) ? num16 : num15);
				int num88 = ((num14 == 1) ? num15 : num16);
				if (num87 != -1 && !Collision.CanHit(npc.Center, 0, 0, Main.npc[num87].Center, 0, 0))
				{
					num87 = ((num88 == -1 || !Collision.CanHit(npc.Center, 0, 0, Main.npc[num88].Center, 0, 0)) ? (-1) : num88);
				}
				result.IntValue = num87;
				if (num87 != -1) result.BoolValue = B(npc.position.X < Main.npc[num87].position.X);
				break;
			}
			case 724:
				Style7PickTarget(npc, ref c, ref result);
				break;
			case 725:
			{
				bool flag32 = false;
				for (int num94 = 0; num94 < Main.maxNPCs; num94++)
				{
					NPC nPC3 = Main.npc[num94];
					if (nPC3.active && nPC3.townNPC && !(npc.Distance(nPC3.Center) > 1200f) && nPC3.FindBuffIndex(165) == -1)
					{
						flag32 = true;
						break;
					}
				}
				result.BoolValue = B(flag32);
				break;
			}
			case 726:
				Style7ChatPartner(npc, c.Ints[1], c.Ints[2]);
				break;
			case 727:
				Style7PlayerPick(npc, c.Ints[1], c.Ints[2], c.Ints[3]);
				break;
			case 728:
				Style7SitCheck(npc, c.Ints[1], c.Ints[2], ref result);
				break;
			case 729:
			{
				bool plot = Utils.PlotTileLine(npc.Top, npc.Bottom, npc.width, DelegateMethods.SearchAvoidedByNPCs);
				bool flag36 = false;
				if (plot)
				{
					Point point2 = (npc.Center + new Vector2(npc.direction * 10, 0f)).ToTileCoordinates();
					flag36 = WorldGen.InWorld(point2.X, point2.Y, 1);
					if (flag36)
					{
						Tile tileSafely7 = Framing.GetTileSafely(point2.X, point2.Y);
						if (!tileSafely7.nactive() || !TileID.Sets.InteractableByNPCs[tileSafely7.type]) flag36 = false;
					}
				}
				result.IntValue = (plot ? 1 : 0) | (flag36 ? 2 : 0);
				break;
			}
			case 730:
			{
				int num119 = -1;
				for (int num120 = 0; num120 < Main.maxNPCs; num120++)
				{
					NPC nPC6 = Main.npc[num120];
					if (nPC6.active && nPC6.townNPC && nPC6.life != nPC6.lifeMax && (num119 == -1 || nPC6.lifeMax - nPC6.life > Main.npc[num119].lifeMax - Main.npc[num119].life) && Collision.CanHitLine(npc.position, npc.width, npc.height, nPC6.position, nPC6.width, nPC6.height) && npc.Distance(nPC6.Center) < 500f)
					{
						num119 = num120;
					}
				}
				result.IntValue = num119;
				if (num119 != -1) result.BoolValue = B(npc.position.X < Main.npc[num119].position.X);
				break;
			}
			case 731:
				Style7Method(ref _s7ShimmerLand, "AI_007_TownEntities_Shimmer_TeleportToLandingSpot").Invoke(npc, null);
				break;
			case 732:
				NetMessage.SendData(56, -1, -1, null, npc.whoAmI);
				npc.Teleport(npc.position, 12);
				ParticleOrchestrator.BroadcastParticleSpawn(ParticleOrchestraType.ShimmerTownNPC, new ParticleOrchestraSettings
				{
					PositionInWorld = npc.Center
				});
				if (npc.townNpcVariationIndex == 1) AchievementsHelper.NotifyProgressionEvent(43);
				break;
			default:
				return;
		}
		handled = true;
	}

	private static void Style7Setup(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result)
	{
		int num6 = c.Ints[1], num7 = c.Ints[2];
		object[] args = { num6, num7, 0, 0 };
		Style7Method(ref _s7FindRest, "AI_007_FindGoodRestingSpot").Invoke(npc, args);
		int floorX = (int)args[2], floorY = (int)args[3];
		if (npc.type == 441) NPC.taxCollector = true;
		bool flag5 = false;
		int num8 = 0;
		if (c.Ints[3] == 0)
		{
			for (int j = 0; j < 255; j++)
			{
				if (!Main.player[j].active || Main.player[j].talkNPC != npc.whoAmI) continue;
				flag5 = true;
				if (npc.ai[0] != 10f && npc.ai[0] != 12f && npc.ai[0] != 14f && npc.ai[0] != 15f)
				{
					if (npc.ai[0] != 0f) npc.netUpdate = true;
					npc.ai[0] = 0f;
					npc.ai[1] = 300f;
					npc.localAI[3] = 100f;
					num8 = ((!(Main.player[j].position.X + (float)(Main.player[j].width / 2) < npc.position.X + (float)(npc.width / 2))) ? 1 : (-1));
				}
			}
		}
		bool loaded = WorldGen.IsTileLoaded(num6, num7);
		bool tile666 = loaded && Main.tile[num6, num7].type == 666;
		bool dungeon = loaded && Main.tileDungeon[Main.tile[num6, num7].type];
		result.IntValue = (floorX + 1) | ((floorY + 1) << 15);
		result.FloatValue = num8;
		result.BoolValue = (byte)((flag5 ? 1 : 0) | (loaded ? 2 : 0) | (tile666 ? 4 : 0) | (dungeon ? 8 : 0));
	}

	private static void Style7Danger(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result)
	{
		bool flag5 = c.Ints[1] != 0;
		float num11 = c.Floats[0], num10 = c.Floats[1];
		int type = npc.type;
		Vector2 center = npc.Center;
		bool flag16 = false, flag17 = false, flag18 = false;
		float num12 = -1f, num13 = -1f;
		int num15 = -1, num16 = -1;
		for (int m = 0; m < Main.maxNPCs; m++)
		{
			if (!Main.npc[m].active || NPCID.Sets.CritterThatCanTurnOnPlayers[Main.npc[m].type] || Main.npc[m].type == 690 || ((Main.npc[m].friendly || Main.npc[m].damage <= 0) && !Main.npc[m].stinky) || m == npc.whoAmI || !(Main.npc[m].Distance(center) < num11) || (type == 453 && NPCID.Sets.Skeletons[Main.npc[m].type]) || (!Main.npc[m].noTileCollide && !Collision.CanHit(center, 0, 0, Main.npc[m].Center, 0, 0)))
			{
				continue;
			}
			flag16 = true;
			if (Main.npc[m].Distance(center) >= num10) continue;
			bool flag20 = Main.npc[m].CanBeChasedBy(npc);
			flag17 = true;
			if (Main.npc[m].stinky) flag18 = true;
			float num17 = Main.npc[m].Center.X - center.X;
			if (type == 614)
			{
				if (num17 < 0f && (num12 == -1f || num17 > num12))
				{
					num13 = num17;
					num16 = m;
				}
				if (num17 > 0f && (num13 == -1f || num17 < num13))
				{
					num12 = num17;
					num15 = m;
				}
				continue;
			}
			if (num17 < 0f && (num12 == -1f || num17 > num12))
			{
				num12 = num17;
				if (flag20) num15 = m;
			}
			if (num17 > 0f && (num13 == -1f || num17 < num13))
			{
				num13 = num17;
				if (flag20) num16 = m;
			}
		}
		if (!flag17 && !flag5)
		{
			for (int n = 0; n < 255; n++)
			{
				if (Main.player[n].active && !Main.player[n].dead && Main.player[n].stinky && Main.player[n].Distance(center) < num10 && (Main.player[n].stinky || (type != 633 && type != 37 && type != 441 && type != 228 && type != 107 && type != 453)))
				{
					flag17 = true;
					flag18 = true;
					float num18 = Main.player[n].Center.X - center.X;
					if (num18 < 0f && (num12 == -1f || num18 > num12))
					{
						num12 = num18;
						num15 = n;
					}
					if (num18 > 0f && (num13 == -1f || num18 < num13))
					{
						num13 = num18;
						num16 = n;
					}
				}
			}
		}
		int num14 = ((num12 == -1f) ? 1 : ((num13 != -1f) ? (num13 < 0f - num12).ToDirectionInt() : (-1)));
		float num19 = 0f;
		if (num12 != -1f) num19 = 0f - num12;
		if (num19 == 0f || (num13 < num19 && num13 > 0f)) num19 = num13;
		result.IntValue = (flag16 ? 1 : 0) | (flag17 ? 2 : 0) | (flag18 ? 4 : 0) | ((num15 + 1) << 3) | ((num16 + 1) << 12) | (num14 == 1 ? 1 << 21 : 0);
		result.FloatValue = num19;
	}

	private static void Style7CloseDoor(NPC npc)
	{
		Tile tileSafely = Framing.GetTileSafely(npc.doorX, npc.doorY);
		bool far;
		if (tileSafely.type == 11)
		{
			if (WorldGen.CloseDoor(npc.doorX, npc.doorY))
			{
				npc.closeDoor = false;
				NetMessage.SendData(19, -1, -1, null, 1, npc.doorX, npc.doorY, npc.direction);
			}
			far = (npc.position.X + (float)(npc.width / 2)) / 16f > (float)(npc.doorX + 4) || (npc.position.X + (float)(npc.width / 2)) / 16f < (float)(npc.doorX - 4) || (npc.position.Y + (float)(npc.height / 2)) / 16f > (float)(npc.doorY + 4) || (npc.position.Y + (float)(npc.height / 2)) / 16f < (float)(npc.doorY - 4);
			if (far) npc.closeDoor = false;
		}
		else if (tileSafely.type == 389)
		{
			if (WorldGen.ShiftTallGate(npc.doorX, npc.doorY, closing: true))
			{
				npc.closeDoor = false;
				NetMessage.SendData(19, -1, -1, null, 5, npc.doorX, npc.doorY);
			}
			far = (npc.position.X + (float)(npc.width / 2)) / 16f > (float)(npc.doorX + 4) || (npc.position.X + (float)(npc.width / 2)) / 16f < (float)(npc.doorX - 4) || (npc.position.Y + (float)(npc.height / 2)) / 16f > (float)(npc.doorY + 4) || (npc.position.Y + (float)(npc.height / 2)) / 16f < (float)(npc.doorY - 4);
			if (far) npc.closeDoor = false;
		}
		else
		{
			npc.closeDoor = false;
		}
	}

	private static bool Style7OpenDoor(NPC npc, int num24, int doorY)
	{
		if (WorldGen.OpenDoor(num24, doorY, npc.direction))
		{
			npc.closeDoor = true;
			npc.doorX = num24;
			npc.doorY = doorY;
			NetMessage.SendData(19, -1, -1, null, 0, num24, doorY, npc.direction);
			npc.netUpdate = true;
			npc.ai[1] += 80f;
			return true;
		}
		if (WorldGen.OpenDoor(num24, doorY, -npc.direction))
		{
			npc.closeDoor = true;
			npc.doorX = num24;
			npc.doorY = doorY;
			NetMessage.SendData(19, -1, -1, null, 0, num24, doorY, -npc.direction);
			npc.netUpdate = true;
			npc.ai[1] += 80f;
			return true;
		}
		if (WorldGen.ShiftTallGate(num24, doorY, closing: false))
		{
			npc.closeDoor = true;
			npc.doorX = num24;
			npc.doorY = doorY;
			NetMessage.SendData(19, -1, -1, null, 4, num24, doorY);
			npc.netUpdate = true;
			npc.ai[1] += 80f;
			return true;
		}
		return false;
	}

	private static void Style7MarkShot(NPC npc, int index)
	{
		Main.projectile[index].npcProj = true;
		Main.projectile[index].noDropItem = true;
	}

	// ai[0] == 10 (throw): ints = projectile, base damage, num14, num15, num16; floats = speed, aim lift, range, jitter, knockBack.
	private static void Style7FireThrow(NPC npc, ref NativeNpcCommand c)
	{
		int num41 = c.Ints[1], num42 = c.Ints[2], num14 = c.Ints[3], num15 = c.Ints[4], num16 = c.Ints[5];
		float num43 = c.Floats[0], num46 = c.Floats[1], num47 = c.Floats[2], num48 = c.Floats[3], knockBack = c.Floats[4];
		if (npc.type == 633 && NPC.ShouldBestiaryGirlBeLycantrope())
		{
			num41 = 929;
			num42 = (int)((float)num42 * 1.5f);
		}
		num42 = npc.GetAttackDamage_ForTownNPC((float)num42 * Style7Num2(npc));
		Vector2 vec = -Vector2.UnitY;
		if (num14 == 1 && npc.spriteDirection == 1 && num16 != -1)
		{
			vec = npc.DirectionTo(Main.npc[num16].Center + new Vector2(0f, (0f - num46) * MathHelper.Clamp(npc.Distance(Main.npc[num16].Center) / num47, 0f, 1f)));
		}
		if (num14 == -1 && npc.spriteDirection == -1 && num15 != -1)
		{
			vec = npc.DirectionTo(Main.npc[num15].Center + new Vector2(0f, (0f - num46) * MathHelper.Clamp(npc.Distance(Main.npc[num15].Center) / num47, 0f, 1f)));
		}
		if (vec.HasNaNs() || Math.Sign(vec.X) != npc.spriteDirection)
		{
			vec = new Vector2(npc.spriteDirection, -1f);
		}
		vec *= num43;
		vec += Utils.RandomVector2(Main.rand, 0f - num48, num48);
		int num49;
		if (npc.type == 124)
		{
			num49 = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), npc.Center.X + (float)(npc.spriteDirection * 16), npc.Center.Y - 2f, vec.X, vec.Y, num41, num42, knockBack, Main.myPlayer, 0f, npc.whoAmI, npc.townNpcVariationIndex);
		}
		else
		{
			num49 = ((npc.type != 142) ? Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), npc.Center.X + (float)(npc.spriteDirection * 16), npc.Center.Y - 2f, vec.X, vec.Y, num41, num42, knockBack, Main.myPlayer) : Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), npc.Center.X + (float)(npc.spriteDirection * 16), npc.Center.Y - 2f, vec.X, vec.Y, num41, num42, knockBack, Main.myPlayer, 0f, Main.rand.Next(5)));
		}
		Style7MarkShot(npc, num49);
		if (npc.type == 588) Main.projectile[num49].timeLeft = 480;
		if (npc.type == 107) Main.projectile[num49].timeLeft = 480;
	}

	// ai[0] == 12 (shoot): ints = projectile, base damage, num57, num55, bits (1 fire, 2 flag29 aim, 4 the 229 close check);
	// floats = speed, jitter, knockBack.
	private static void Style7FireShoot(NPC npc, ref NativeNpcCommand c)
	{
		int num50 = c.Ints[1], num51 = c.Ints[2], num57 = c.Ints[3], num55 = c.Ints[4], bits = c.Ints[5];
		float num52 = c.Floats[0], num56 = c.Floats[1], knockBack2 = c.Floats[2];
		if ((bits & 4) != 0 && npc.Distance(Main.npc[num57].Center) < (float)NPCID.Sets.PrettySafe[npc.type])
		{
			num56 = 0.1f;
			num50 = 162;
			num51 = 50;
			knockBack2 = 10f;
			num52 = 24f;
		}
		num51 = npc.GetAttackDamage_ForTownNPC((float)num51 * Style7Num2(npc));
		if ((bits & 1) != 0)
		{
			Vector2 vec2 = Vector2.Zero;
			if (num57 != -1)
			{
				vec2 = npc.DirectionTo(Main.npc[num57].Center + new Vector2(0f, -num55));
			}
			if (vec2.HasNaNs() || Math.Sign(vec2.X) != npc.spriteDirection)
			{
				vec2 = new Vector2(npc.spriteDirection, 0f);
			}
			vec2 *= num52;
			vec2 += Utils.RandomVector2(Main.rand, 0f - num56, num56);
			int num58 = ((npc.type != 227) ? Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), npc.Center.X + (float)(npc.spriteDirection * 16), npc.Center.Y - 2f, vec2.X, vec2.Y, num50, num51, knockBack2, Main.myPlayer) : Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), npc.Center.X + (float)(npc.spriteDirection * 16), npc.Center.Y - 2f, vec2.X, vec2.Y, num50, num51, knockBack2, Main.myPlayer, 0f, (float)Main.rand.Next(12) / 6f));
			Style7MarkShot(npc, num58);
		}
		if ((bits & 2) != 0)
		{
			Vector2 vector2 = npc.DirectionTo(Main.npc[num57].Center);
			if (vector2.Y <= 0.5f && vector2.Y >= -0.5f)
			{
				npc.ai[2] = vector2.Y;
			}
		}
	}

	// ai[0] == 13 (the nurse's heal).
	private static void Style7FireHeal(NPC npc)
	{
		Vector2 vec3 = npc.DirectionTo(Main.npc[(int)npc.ai[2]].Center + new Vector2(0f, -20f));
		if (vec3.HasNaNs() || Math.Sign(vec3.X) == -npc.spriteDirection)
		{
			vec3 = new Vector2(npc.spriteDirection, -1f);
		}
		vec3 *= 8f;
		int num59 = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), npc.Center.X + (float)(npc.spriteDirection * 16), npc.Center.Y - 2f, vec3.X, vec3.Y, 584, 0, 0f, Main.myPlayer, npc.ai[2]);
		Style7MarkShot(npc, num59);
	}

	// ai[0] == 14 (magic): ints = projectile, base damage, num69; floats = speed, aim lift, range, jitter, knockBack.
	private static void Style7FireMagic(NPC npc, ref NativeNpcCommand c)
	{
		int num60 = c.Ints[1], num61 = c.Ints[2], num69 = c.Ints[3];
		float num62 = c.Floats[0], num65 = c.Floats[1], num66 = c.Floats[2], num68 = c.Floats[3], knockBack3 = c.Floats[4];
		num61 = npc.GetAttackDamage_ForTownNPC((float)num61 * Style7Num2(npc));
		Vector2 vec4 = Vector2.Zero;
		if (num69 != -1)
		{
			vec4 = npc.DirectionTo(Main.npc[num69].Center + new Vector2(0f, (0f - num65) * MathHelper.Clamp(npc.Distance(Main.npc[num69].Center) / num66, 0f, 1f)));
		}
		if (vec4.HasNaNs() || Math.Sign(vec4.X) != npc.spriteDirection)
		{
			vec4 = new Vector2(npc.spriteDirection, 0f);
		}
		vec4 *= num62;
		vec4 += Utils.RandomVector2(Main.rand, 0f - num68, num68);
		if (npc.type == 108)
		{
			int num70 = Utils.SelectRandom<int>(Main.rand, 1, 1, 1, 1, 2, 2, 3);
			for (int num71 = 0; num71 < num70; num71++)
			{
				Vector2 vector3 = Utils.RandomVector2(Main.rand, -3.4f, 3.4f);
				int num72 = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), npc.Center.X + (float)(npc.spriteDirection * 16), npc.Center.Y - 2f, vec4.X + vector3.X, vec4.Y + vector3.Y, num60, num61, knockBack3, Main.myPlayer, 0f, 0f, npc.townNpcVariationIndex);
				Style7MarkShot(npc, num72);
			}
		}
		else if (npc.type == 160)
		{
			if (num69 != -1)
			{
				NPC target = Main.npc[num69];
				Vector2 vector4 = target.position - target.Size * 2f + target.Size * Utils.RandomVector2(Main.rand, 0f, 1f) * 5f;
				int num73 = 10;
				while (num73 > 0 && WorldGen.SolidTile(Framing.GetTileSafely((int)vector4.X / 16, (int)vector4.Y / 16)))
				{
					num73--;
					vector4 = target.position - target.Size * 2f + target.Size * Utils.RandomVector2(Main.rand, 0f, 1f) * 5f;
				}
				int num74 = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), vector4.X, vector4.Y, 0f, 0f, num60, num61, knockBack3, Main.myPlayer, 0f, 0f, npc.townNpcVariationIndex);
				Style7MarkShot(npc, num74);
			}
		}
		else if (npc.type == 663)
		{
			if (num69 != -1)
			{
				NPC target = Main.npc[num69];
				Vector2 vector5 = target.position + target.Size * Utils.RandomVector2(Main.rand, 0f, 1f) * 1f;
				int num75 = 5;
				while (num75 > 0 && WorldGen.SolidTile(Framing.GetTileSafely((int)vector5.X / 16, (int)vector5.Y / 16)))
				{
					num75--;
					vector5 = target.position + target.Size * Utils.RandomVector2(Main.rand, 0f, 1f) * 1f;
				}
				int num76 = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), vector5.X, vector5.Y, 0f, 0f, num60, num61, knockBack3, Main.myPlayer, 0f, 0f, npc.townNpcVariationIndex);
				Style7MarkShot(npc, num76);
			}
		}
		else if (npc.type == 20)
		{
			int num77 = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), npc.Center.X + (float)(npc.spriteDirection * 16), npc.Center.Y - 2f, vec4.X, vec4.Y, num60, num61, knockBack3, Main.myPlayer, 0f, npc.whoAmI, npc.townNpcVariationIndex);
			Style7MarkShot(npc, num77);
		}
		else
		{
			int num78 = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), npc.Center.X + (float)(npc.spriteDirection * 16), npc.Center.Y - 2f, vec4.X, vec4.Y, num60, num61, knockBack3, Main.myPlayer);
			Style7MarkShot(npc, num78);
		}
	}

	// ai[0] == 15 (swing): ints = base damage, item width, item height; floats = knockBack.
	private static void Style7Swing(NPC npc, ref NativeNpcCommand c)
	{
		int num80 = c.Ints[1], num82 = c.Ints[2], num83 = c.Ints[3];
		float num81 = c.Floats[0];
		if (npc.type == 441 && npc.GivenName == "Andrew")
		{
			num80 *= 2;
			num81 *= 2f;
		}
		num80 = npc.GetAttackDamage_ForTownNPC((float)num80 * Style7Num2(npc));
		Tuple<Vector2, float> swingStats = npc.GetSwingStats(NPCID.Sets.AttackTime[npc.type] * 2, (int)npc.ai[1], npc.spriteDirection, num82, num83);
		Rectangle itemRectangle = new Rectangle((int)swingStats.Item1.X, (int)swingStats.Item1.Y, num82, num83);
		if (npc.spriteDirection == -1)
		{
			itemRectangle.X -= num82;
		}
		itemRectangle.Y -= num83;
		npc.TweakSwingStats(NPCID.Sets.AttackTime[npc.type] * 2, (int)npc.ai[1], npc.spriteDirection, ref itemRectangle);
		int myPlayer = Main.myPlayer;
		for (int num84 = 0; num84 < Main.maxNPCs; num84++)
		{
			NPC nPC2 = Main.npc[num84];
			if (nPC2.active && nPC2.immune[myPlayer] == 0 && !nPC2.dontTakeDamage && !nPC2.friendly && nPC2.damage > 0 && itemRectangle.Intersects(nPC2.Hitbox) && (nPC2.noTileCollide || Collision.CanHit(npc.position, npc.width, npc.height, nPC2.position, nPC2.width, nPC2.height)))
			{
				nPC2.StrikeNPCNoInteraction(num80, num81, npc.spriteDirection);
				nPC2.netUpdate = true;
				nPC2.immune[myPlayer] = (int)npc.ai[1] + 2;
			}
		}
		InvalidateContext();
	}

	// The attack target pick of the attack starts: ints = mode (0 CanHit, 1 CanHitLine), num14, num15, num16, 633 reach.
	private static void Style7PickTarget(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result)
	{
		bool line = c.Ints[1] != 0;
		int num14 = c.Ints[2], num15 = c.Ints[3], num16 = c.Ints[4];
		int a = ((num14 == 1) ? num16 : num15);
		int b = ((num14 == 1) ? num15 : num16);
		Func<int, bool> clear = i => line ? Collision.CanHitLine(npc.Center, 0, 0, Main.npc[i].Center, 0, 0) : Collision.CanHit(npc.Center, 0, 0, Main.npc[i].Center, 0, 0);
		if (a != -1 && !clear(a))
		{
			a = ((b == -1 || !clear(b)) ? (-1) : b);
		}
		if (a != -1 && c.Ints[5] != 0 && !(Vector2.Distance(npc.Center, Main.npc[a].Center) <= 50f))
		{
			a = -1;
		}
		result.IntValue = a;
		if (a != -1)
		{
			result.BoolValue = B(npc.position.X < Main.npc[a].position.X);
			result.FloatValue = npc.DirectionTo(Main.npc[a].Center).Y;
		}
	}

	private static void Style7ChatPartner(NPC npc, int kind, int duration)
	{
		int num96 = 100;
		int num97 = 20;
		for (int num98 = 0; num98 < Main.maxNPCs; num98++)
		{
			NPC nPC4 = Main.npc[num98];
			bool flag33 = (nPC4.ai[0] == 1f && nPC4.closeDoor) || (nPC4.ai[0] == 1f && nPC4.ai[1] > 200f) || nPC4.ai[0] > 1f || nPC4.wet;
			bool pet = kind == 16 && NPCID.Sets.IsTownPet[nPC4.type];
			if (nPC4 != npc && nPC4.active && nPC4.CanBeTalkedTo && !pet && !flag33 && nPC4.Distance(npc.Center) < (float)num96 && nPC4.Distance(npc.Center) > (float)num97 && Collision.CanHit(npc.Center, 0, 0, nPC4.Center, 0, 0))
			{
				int num99 = (npc.position.X < nPC4.position.X).ToDirectionInt();
				npc.ai[0] = kind;
				npc.ai[1] = duration;
				npc.ai[2] = num98;
				if (kind == 16)
				{
					npc.localAI[2] = Main.rand.Next(4);
					npc.localAI[3] = Main.rand.Next(3 - (int)npc.localAI[2]);
				}
				npc.direction = num99;
				npc.netUpdate = true;
				nPC4.ai[0] = kind + 1;
				nPC4.ai[1] = duration;
				nPC4.ai[2] = npc.whoAmI;
				if (kind == 16)
				{
					nPC4.localAI[2] = 0f;
					nPC4.localAI[3] = 0f;
				}
				nPC4.direction = -num99;
				nPC4.netUpdate = true;
				break;
			}
		}
		InvalidateContext();
	}

	private static void Style7PlayerPick(NPC npc, int kind, int duration, int range)
	{
		for (int num107 = 0; num107 < 255; num107++)
		{
			Player player = Main.player[num107];
			bool ok = kind == 7 ? player.CanBeTalkedTo : (player.active && !player.dead);
			if (ok && player.Distance(npc.Center) < (float)range && Collision.CanHitLine(npc.Top, 0, 0, player.Top, 0, 0))
			{
				int num108 = (npc.position.X < player.position.X).ToDirectionInt();
				npc.ai[0] = kind;
				npc.ai[1] = duration;
				npc.ai[2] = num107;
				npc.direction = num108;
				npc.netUpdate = true;
				break;
			}
		}
	}

	private static void Style7SitCheck(NPC npc, int x, int y, ref NativeNpcHostResult result)
	{
		Point point = new Point(x, y);
		bool flag35 = WorldGen.InWorld(point.X, point.Y, 1);
		if (flag35)
		{
			for (int num117 = 0; num117 < Main.maxNPCs; num117++)
			{
				if (Main.npc[num117].active && Main.npc[num117].aiStyle == 7 && Main.npc[num117].townNPC && Main.npc[num117].ai[0] == 5f && (Main.npc[num117].Bottom + Vector2.UnitY * -2f).ToTileCoordinates() == point)
				{
					flag35 = false;
					break;
				}
			}
			for (int num118 = 0; num118 < 255; num118++)
			{
				if (Main.player[num118].active && Main.player[num118].sitting.isSitting && Main.player[num118].Center.ToTileCoordinates() == point)
				{
					flag35 = false;
					break;
				}
			}
		}
		int right = 0;
		if (flag35)
		{
			Tile tile2 = Main.tile[point.X, point.Y];
			flag35 = tile2.type == 15 || tile2.type == 497;
			if (flag35 && tile2.type == 15 && tile2.frameY >= 1080 && tile2.frameY <= 1098)
			{
				flag35 = false;
			}
			if (flag35) right = tile2.frameX != 0 ? 1 : 0;
		}
		result.BoolValue = B(flag35);
		result.IntValue = right;
	}
}
