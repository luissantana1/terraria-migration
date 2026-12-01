// ABI 34 integration gate I5 (unit 34 `sets`) CALLs 648..651 (plans/58, the gate). Each runs one managed statement of
// UpdateArmorSets, Update_TimerCrit, Update_SnappingStone or UpdateMaxTurrets on the real objects. Dispatched from
// PlayerCalls.cs ExecuteCall, before the reflected range.
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Drawing;
using Terraria.ID;

namespace Terraria.PortDiag;

internal static unsafe partial class PlayerBridge
{
	internal const int SetCallBonusEffect = 648, SetCallTimerCritEffects = 649, SetCallSnappingStoneRecharge = 650, SetCallMaxTurretsBody = 651;

	private static bool ExecuteSetCall(Player p, int id, ref NativeNpcCommand c, NativePlayerHostResult* result)
	{
		int a1 = c.Ints[1];
		switch (id)
		{
			case SetCallBonusEffect:
				// ArmorSetBonuses.GetCompleteSet(new ArmorSetBonus.QueryContext(this))?.Effect(this) (pristine 16419).
				ArmorSetBonuses.GetCompleteSet(new ArmorSetBonus.QueryContext(p))?.Effect(p);
				InvalidateContext();
				return true;
			case SetCallTimerCritEffects:
			{
				// Update_TimerCrit, the accTimerCrit branch (pristine 28546-28566). accTimerCritCharge is 1000 here.
				float num = 1000f;
				SoundEngine.PlaySound(SoundID.Item28, p.MountedCenter, -0.9f, 0.04f);
				for (int i = 0; i < 5; i++)
				{
					Dust dust = Dust.NewDustPerfect(p.position, 228, null, 255);
					dust.noLight = true;
					dust.noGravity = true;
					dust.scale = 0.9f;
					dust.fadeIn = 1.1f;
					dust.position.Y = p.position.Y + (float)p.height * (1f - p.accTimerCritCharge / num);
					dust.position.X = p.position.X - (float)p.width * 0.3f + 1.6f * Main.rand.NextFloat() * (float)p.width;
					dust.velocity.Y = 0.01f;
					dust.velocity *= 0.5f;
					dust.velocity.Y *= 3f;
					dust.customData = p;
					dust.noLightEmittance = true;
				}
				InvalidateContext();
				return true;
			}
			case SetCallSnappingStoneRecharge:
				// Update_SnappingStone, the recharge sound and particle (pristine 28616-28633). a1: 1 stone, 2 pyroclast, 3 ruin.
				if (a1 == 1)
				{
					SoundEngine.PlaySound(SoundID.Item30, p.MountedCenter, -0.9f, 0.08f);
					ParticleOrchestrator.BroadcastOrRequestParticleSpawn(ParticleOrchestraType.SnappingStoneRecharge);
				}
				else if (a1 == 2)
				{
					SoundEngine.PlaySound(SoundID.Item20, p.MountedCenter);
					ParticleOrchestrator.BroadcastOrRequestParticleSpawn(ParticleOrchestraType.PyroclasticStoneRecharge);
				}
				else if (a1 == 3)
				{
					SoundEngine.PlaySound(SoundID.Item28, p.MountedCenter, -0.9f, 0.08f);
					ParticleOrchestrator.BroadcastOrRequestParticleSpawn(ParticleOrchestraType.ArmletOfRuinRecharge);
				}
				return true;
			case SetCallMaxTurretsBody:
			{
				// UpdateMaxTurrets after the owner check (pristine 53794-53822).
				var list = new System.Collections.Generic.List<Projectile>();
				for (int i = 0; i < 1000; i++)
				{
					if (Main.projectile[i].WipableTurret)
						list.Add(Main.projectile[i]);
				}
				int num = 0;
				while (list.Count > p.maxTurrets && ++num < 1000)
				{
					Projectile projectile = list[0];
					for (int j = 1; j < list.Count; j++)
					{
						if (list[j].timeLeft < projectile.timeLeft)
							projectile = list[j];
					}
					projectile.Kill();
					list.Remove(projectile);
				}
				InvalidateContext();
				return true;
			}
			default:
				return false;
		}
	}
}
