using System;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.Graphics.CameraModifiers;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 123 (AI_123_Deerclops and helpers, NPC.cs 44510..45233): the host half of
// rust/crates/terraria_rs/src/npc/ai_123.rs (ids 12300..). Bodies are the pristine statements, with `this` as `npc`; the
// private helpers (spikes, rubble, passive shadow hands) are copied here verbatim since they are not reachable.
internal static unsafe partial class NpcBridge
{
	private const int Style123PresentationEnrageDust = 12300, Style123PresentationNet = 12301, Style123PresentationScream = 12302, Style123PresentationRubbleSound = 12303, Style123PresentationPunch = 12304, Style123PresentationFrost = 12305, Style123PresentationHitEffect = 12306, Style123PresentationDeerclopsStep = 12307;
	private const int Style123ServiceStart = 12300, Style123ServiceHands = 12301, Style123ServiceSnow = 12302, Style123ServiceFreezable = 12303, Style123ServiceSpikesForward = 12304, Style123ServiceSpikesBoth = 12305, Style123ServiceRubble = 12306, Style123ServiceShadows = 12307;

	static partial void PresentationStyle123(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style123PresentationEnrageDust:
				for (int i = 0; i < c.Ints[1]; i++)
				{
					Dust.NewDustDirect(npc.position, npc.width, npc.height, 109, 0f, -3f, 0, default, 1.4f).noGravity = true;
				}
				break;
			case Style123PresentationNet:
				npc.NetUpdateIgnoreSpamLimit();
				break;
			case Style123PresentationScream:
				SoundEngine.PlaySound(SoundID.DeerclopsScream, npc.Center);
				break;
			case Style123PresentationRubbleSound:
				SoundEngine.PlaySound(SoundID.DeerclopsRubbleAttack, npc.Center);
				if (Main.netMode != 2)
				{
					PunchCameraModifier modifier5 = new PunchCameraModifier(npc.Center, new Vector2(0f, -1f), 20f, 6f, 30, 1000f, "Deerclops");
					Main.instance.CameraModifiers.Add(modifier5);
				}
				break;
			case Style123PresentationPunch:
			{
				PunchCameraModifier modifier = new PunchCameraModifier(npc.Center, (Main.rand.NextFloat() * (MathF.PI * 2f)).ToRotationVector2(), 20f, 6f, 20, 1000f, "Deerclops");
				Main.instance.CameraModifiers.Add(modifier);
				break;
			}
			case Style123PresentationFrost:
				if (Main.netMode != 2)
				{
					PunchCameraModifier modifier4 = new PunchCameraModifier(npc.Center, (Main.rand.NextFloat() * (MathF.PI * 2f)).ToRotationVector2(), 20f, 6f, 20, 1000f, "Deerclops");
					Main.instance.CameraModifiers.Add(modifier4);
				}
				if (Main.netMode != 2)
				{
					Player player = Main.player[Main.myPlayer];
					int num9 = 32;
					int time = 720;
					if (!player.dead && player.active && player.FindBuffIndex(num9) == -1 && (player.Center - npc.Center).Length() < 800f && !player.creativeGodMode)
					{
						player.AddBuff(num9, time);
					}
				}
				break;
			case Style123PresentationHitEffect:
				npc.HitEffect();
				break;
			case Style123PresentationDeerclopsStep:
				SoundEngine.PlaySound(SoundID.DeerclopsStep, npc.Bottom);
				break;
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle123(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style123ServiceStart:
				NPC.deerclopsBoss = npc.whoAmI;
				result.IntValue = Main.dayRate;
				break;
			case Style123ServiceHands:
				Style123SpawnPassiveShadowHands(npc, c.Floats[0], 10);
				break;
			case Style123ServiceSnow:
			{
				int p = c.Ints[1];
				result.BoolValue = B(p >= 0 && p < Main.player.Length && Main.player[p] != null && Main.player[p].ZoneSnow);
				break;
			}
			case Style123ServiceFreezable:
			{
				int p = c.Ints[1];
				Player player = p >= 0 && p < Main.player.Length ? Main.player[p] : null;
				result.BoolValue = B(player != null && !player.buffImmune[32] && player.FindBuffIndex(32) == -1);
				break;
			}
			case Style123ServiceSpikesForward:
				Style123MakeSpikesForward(npc, 1);
				break;
			case Style123ServiceSpikesBoth:
				Style123MakeSpikesBothSides(npc, 1);
				break;
			case Style123ServiceRubble:
			{
				NPCAimedTarget targetData = npc.GetTargetData();
				int num11 = 32;
				Point sourceTileCoords = npc.Top.ToTileCoordinates();
				int num12 = 20;
				int distancedByThisManyTiles = 1;
				float upBiasPerSpike = 200f;
				sourceTileCoords.X += npc.direction * 3;
				sourceTileCoords.Y -= 10;
				int num13 = (int)npc.ai[1] - num11;
				int num14 = 1;
				int num15 = num13 / num14 * num14;
				int num16 = num15 + num14;
				if (num13 % num14 != 0)
				{
					num16 = num15;
				}
				for (int j = num15; j < num16 && j < num12; j++)
				{
					Style123ShootRubbleUp(npc, ref targetData, ref sourceTileCoords, num12, distancedByThisManyTiles, upBiasPerSpike, j);
				}
				break;
			}
			case Style123ServiceShadows:
				for (int i = 0; i < 6; i++)
				{
					Projectile.RandomizeInsanityShadowFor(Main.player[npc.target], isHostile: true, out var spawnposition, out var spawnvelocity, out var ai, out var ai2);
					Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), spawnposition, spawnvelocity, 965, 15, 0f, Main.myPlayer, ai, ai2);
				}
				break;
			default:
				return;
		}
		handled = true;
	}

	private static void Style123SpawnPassiveShadowHands(NPC npc, float lifePercent, int shadowHandDamage)
	{
		int num = (int)Utils.Remap(lifePercent, 1f, 0f, 80f, 40f);
		npc.localAI[2]++;
		int num2 = (int)npc.localAI[2];
		if (num2 % num != 0)
		{
			return;
		}
		int num3 = num2 / num;
		if (num2 / num >= 3)
		{
			npc.localAI[2] = 0f;
		}
		for (int i = 0; i < 255; i++)
		{
			if (npc.Boss_CanShootExtraAt(i, num3 % 3, 3, 1200f, alwaysSkipMainTarget: false))
			{
				Projectile.RandomizeInsanityShadowFor(Main.player[i], isHostile: true, out var spawnposition, out var spawnvelocity, out var ai, out var ai2);
				Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), spawnposition, spawnvelocity, 965, shadowHandDamage, 0f, Main.myPlayer, ai, ai2);
			}
		}
	}

	private static void Style123ShootRubbleUp(NPC npc, ref NPCAimedTarget targetData, ref Point sourceTileCoords, int howMany, int distancedByThisManyTiles, float upBiasPerSpike, int whichOne)
	{
		int num = 18;
		int num2 = whichOne * distancedByThisManyTiles;
		for (int i = 0; i < 35; i++)
		{
			int num3 = sourceTileCoords.X + num2 * npc.direction;
			int num4 = sourceTileCoords.Y + i;
			if (WorldGen.SolidTile(num3, num4))
			{
				Vector2 vector = targetData.Center + new Vector2(num2 * npc.direction * 20, (0f - upBiasPerSpike) * (float)howMany + (float)num2 * upBiasPerSpike / (float)distancedByThisManyTiles);
				Vector2 vector2 = new Vector2(num3 * 16 + 8, num4 * 16 + 8);
				Vector2 vector3 = (vector - vector2).SafeNormalize(-Vector2.UnitY);
				vector3 = new Vector2(0f, -1f).RotatedBy((float)(whichOne * npc.direction) * 0.7f * (MathF.PI / 4f / (float)howMany));
				int num5 = Main.rand.Next(Main.projFrames[962] * 4);
				num5 = 6 + Main.rand.Next(6);
				Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), new Vector2(num3 * 16 + 8, num4 * 16 - 8), vector3 * (8f + Main.rand.NextFloat() * 8f), 962, num, 0f, Main.myPlayer, 0f, num5);
				break;
			}
		}
	}

	private static void Style123MakeSpikesForward(NPC npc, int AISLOT_PhaseCounter)
	{
		int num = 4;
		int num2 = 9 * num;
		if (npc.ai[AISLOT_PhaseCounter] < (float)num2)
		{
			return;
		}
		if (Main.netMode != 2 && npc.ai[AISLOT_PhaseCounter] == (float)num2)
		{
			PunchCameraModifier modifier = new PunchCameraModifier(npc.Center, new Vector2(0f, 1f), 20f, 6f, 30, 1000f, "Deerclops");
			Main.instance.CameraModifiers.Add(modifier);
		}
		if (Main.netMode != 1)
		{
			Point sourceTileCoords = npc.Bottom.ToTileCoordinates();
			int num3 = 20;
			int num4 = 1;
			sourceTileCoords.X += npc.direction * 3;
			int num5 = (int)npc.ai[AISLOT_PhaseCounter] - num2;
			int num6 = 4;
			int num7 = num5 / num6 * num6;
			int num8 = num7 + num6;
			if (num5 % num6 != 0)
			{
				num8 = num7;
			}
			for (int i = num7; i < num8 && i < num3; i++)
			{
				int xOffset = i * num4;
				Style123TryMakingSpike(npc, ref sourceTileCoords, npc.direction, num3, i, xOffset);
			}
		}
	}

	private static void Style123MakeSpikesBothSides(NPC npc, int AISLOT_PhaseCounter)
	{
		int num = 56;
		if (npc.ai[AISLOT_PhaseCounter] < (float)num)
		{
			return;
		}
		if (Main.netMode != 2 && npc.ai[AISLOT_PhaseCounter] == (float)num)
		{
			PunchCameraModifier modifier = new PunchCameraModifier(npc.Center, new Vector2(0f, 1f), 20f, 6f, 30, 1000f, "Deerclops");
			Main.instance.CameraModifiers.Add(modifier);
		}
		if (Main.netMode != 1)
		{
			Point sourceTileCoords = npc.Bottom.ToTileCoordinates();
			int num2 = 15;
			int num3 = 1;
			int num4 = (int)npc.ai[AISLOT_PhaseCounter] - num;
			int num5 = 2;
			int num6 = num4 / num5 * num5;
			int num7 = num6 + num5;
			if (num4 % num5 != 0)
			{
				num7 = num6;
			}
			for (int i = num6; i >= 0 && i < num7 && i < num2; i++)
			{
				int xOffset = i * num3;
				Style123TryMakingSpike(npc, ref sourceTileCoords, npc.direction, num2, -i, xOffset);
				Style123TryMakingSpike(npc, ref sourceTileCoords, -npc.direction, num2, -i, xOffset);
			}
		}
	}

	private static void Style123TryMakingSpike(NPC npc, ref Point sourceTileCoords, int dir, int howMany, int whichOne, int xOffset)
	{
		int num = 13;
		int num2 = sourceTileCoords.X + xOffset * dir;
		int num3 = Style123TryMakingSpikeFindBestY(npc, ref sourceTileCoords, num2);
		if (WorldGen.ActiveAndWalkableTile(num2, num3))
		{
			Vector2 vector = new Vector2(num2 * 16 + 8, num3 * 16 - 8);
			Vector2 vector2 = new Vector2(0f, -1f).RotatedBy((float)(whichOne * dir) * 0.7f * (MathF.PI / 4f / (float)howMany));
			Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), vector, vector2, 961, num, 0f, Main.myPlayer, 0f, 0.1f + Main.rand.NextFloat() * 0.1f + (float)xOffset * 1.1f / (float)howMany);
		}
	}

	private static int Style123TryMakingSpikeFindBestY(NPC npc, ref Point sourceTileCoords, int x)
	{
		int num = sourceTileCoords.Y;
		NPCAimedTarget targetData = npc.GetTargetData();
		if (!targetData.Invalid)
		{
			Rectangle hitbox = targetData.Hitbox;
			Vector2 vector = new Vector2(hitbox.Center.X, hitbox.Bottom);
			int num2 = (int)(vector.Y / 16f);
			int num3 = Math.Sign(num2 - num);
			int num4 = num2 + num3 * 15;
			int? num5 = null;
			float num6 = float.PositiveInfinity;
			for (int i = num; i != num4; i += num3)
			{
				if (WorldGen.ActiveAndWalkableTile(x, i))
				{
					float num7 = new Point(x, i).ToWorldCoordinates().Distance(vector);
					if (!num5.HasValue || !(num7 >= num6))
					{
						num5 = i;
						num6 = num7;
					}
				}
			}
			if (num5.HasValue)
			{
				num = num5.Value;
			}
		}
		for (int j = 0; j < 20; j++)
		{
			if (num < 10)
			{
				break;
			}
			if (!WorldGen.SolidTile(x, num))
			{
				break;
			}
			num--;
		}
		for (int k = 0; k < 20; k++)
		{
			if (num > Main.maxTilesY - 10)
			{
				break;
			}
			if (WorldGen.ActiveAndWalkableTile(x, num))
			{
				break;
			}
			num++;
		}
		return num;
	}
}
