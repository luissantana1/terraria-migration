using Microsoft.Xna.Framework;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.Drawing;
using Terraria.GameContent.Events;

namespace Terraria.PortDiag;

// ABI 32 unit 2 `body_b` (plans/58, plans/player-unit-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u2_body_b.rs. Presentation and service ids 202000..=202999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit2(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 202100:
			{
				// Vortex stealth dust 229 (pristine Player.cs 26057-26064), after the native Main.rand.Next(2) == 0.
				Vector2 vector = Vector2.UnitY.RotatedByRandom(6.2831854820251465);
				Dust obj2 = Main.dust[Dust.NewDust(p.Center - vector * 30f, 0, 0, 229)];
				obj2.noGravity = true;
				obj2.position = p.Center - vector * Main.rand.Next(5, 11);
				obj2.velocity = vector.RotatedBy(1.5707963705062866) * 4f;
				obj2.scale = 0.5f + Main.rand.NextFloat();
				obj2.fadeIn = 0.5f;
				handled = true;
				break;
			}
			case 202101:
			{
				// Vortex stealth dust 240 (26067-26074).
				Vector2 vector2 = Vector2.UnitY.RotatedByRandom(6.2831854820251465);
				Dust obj3 = Main.dust[Dust.NewDust(p.Center - vector2 * 30f, 0, 0, 240)];
				obj3.noGravity = true;
				obj3.position = p.Center - vector2 * 12f;
				obj3.velocity = vector2.RotatedBy(-1.5707963705062866) * 2f;
				obj3.scale = 0.5f + Main.rand.NextFloat();
				obj3.fadeIn = 0.5f;
				handled = true;
				break;
			}
			case 202102:
			{
				// Chlorophyte spore cloud (26176-26188), after the native Main.rand.Next(60) == 0.
				Rectangle rect = p.getRect();
				rect.Inflate(-2, -2);
				Vector2 positionInWorld = Main.rand.NextVector2FromRectangle(rect);
				Vector2 vector3 = p.velocity * 0.5f;
				if (vector3.Length() > 5f)
				{
					vector3 = vector3.SafeNormalize(Vector2.Zero) * 5f;
				}
				ParticleOrchestrator.RequestParticleSpawn(clientOnly: true, ParticleOrchestraType.SporeCloud, new ParticleOrchestraSettings
				{
					PositionInWorld = positionInWorld,
					MovementVector = vector3
				});
				handled = true;
				break;
			}
		}
	}

	static partial void ServiceUnit2(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 202000:
			{
				// Local-player scene facts (pristine 25713-25752): the candle / campfire / banner flags and ZoneSandstorm.
				SceneMetrics m = Player.SceneMetrics;
				int bits = 0;
				if (m.ZoneWaterCandle) bits |= 1 << 0;
				if (m.ZonePeaceCandle) bits |= 1 << 1;
				if (m.ZoneShadowCandle) bits |= 1 << 2;
				if (m.HasCampfire) bits |= 1 << 3;
				if (m.HasCatBast) bits |= 1 << 4;
				if (m.HasStarInBottle) bits |= 1 << 5;
				if (m.HasHeartLantern) bits |= 1 << 6;
				if (m.HasSunflower) bits |= 1 << 7;
				if (m.hasBanner) bits |= 1 << 8;
				if (p.ZoneSandstorm) bits |= 1 << 9;
				result->IntValue = bits;
				handled = true;
				break;
			}
			case 202001:
				// Gem scan (25850-25862); native already set gem = -1 and gemCount = 0.
				p.ownedLargeGems = (byte)0;
				for (int num20 = 0; num20 <= 58; num20++)
				{
					if (p.inventory[num20].type == 0 || p.inventory[num20].stack == 0)
					{
						p.inventory[num20].TurnToAir();
					}
					if (p.inventory[num20].type >= 1522 && p.inventory[num20].type <= 1527)
					{
						p.gem = p.inventory[num20].type - 1522;
						p.ownedLargeGems[p.gem] = true;
					}
					if (p.inventory[num20].type == 3643)
					{
						p.gem = 6;
						p.ownedLargeGems[p.gem] = true;
					}
				}
				handled = true;
				break;
			case 202002:
			{
				// The i == Main.myPlayer achievements block (25865-25881).
				int num21 = ((p.GetEffectiveArmor(10).headSlot >= 0) ? p.GetEffectiveArmor(10).headSlot : p.GetEffectiveArmor(0).headSlot);
				int num22 = ((p.GetEffectiveArmor(11).bodySlot >= 0) ? p.GetEffectiveArmor(11).bodySlot : p.GetEffectiveArmor(1).bodySlot);
				int num23 = ((p.GetEffectiveArmor(12).legSlot >= 0) ? p.GetEffectiveArmor(12).legSlot : p.GetEffectiveArmor(2).legSlot);
				if (num21 == 12 && !Main.remixWorld && !Main.IsItRaining && Main.dayTime && Main.time >= 3600.0 && Main.time <= 50400.0 && (double)p.position.Y < Main.worldSurface * 16.0)
				{
					AchievementsHelper.NotifyProgressionEvent(38);
				}
				if (NPC.combatBookWasUsed && NPC.combatBookVolumeTwoWasUsed)
				{
					AchievementsHelper.NotifyProgressionEvent(40);
				}
				if (num21 == 187 && num22 == 249 && num23 == 217)
				{
					AchievementsHelper.NotifyProgressionEvent(41);
				}
				AchievementsHelper.CheckResearchAchievement();
				handled = true;
				break;
			}
			case 202003:
				// DD2 arena (26150-26157): find the hitbox, then ask whether building is blocked at the player's center.
				DD2Event.FindArenaHitbox();
				SetBool(result, DD2Event.ShouldBlockBuilding(p.Center));
				handled = true;
				break;
			case 202004:
				// movementAbilitiesCache (26232-26239): a struct with private fields, so it stays managed.
				if (c.Ints[1] != 0) p.movementAbilitiesCache.CopyFrom(p);
				else p.movementAbilitiesCache.PasteInto(p);
				handled = true;
				break;
			case 202005:
				SetBool(result, WorldGen.IsRope(c.Ints[1], c.Ints[2]));
				handled = true;
				break;
			case 202006:
				// The local player's pulley hop moves the camera (26430): Main.cameraX + position.X - (float)num35.
				Main.cameraX = Main.cameraX + c.Floats[0] - (float)c.Ints[1];
				handled = true;
				break;
			case 202007:
				result->IntValue = NPC.brainOfGravity;
				handled = true;
				break;
		}
	}
}
