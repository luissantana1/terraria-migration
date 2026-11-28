using Microsoft.Xna.Framework;
using ReLogic.Utilities;
using Terraria.Audio;
using Terraria.GameContent.Events;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 106 (Eternia crystal gates), the host side of rust/crates/terraria_rs/src/npc/ai_106.rs (ids 10600..10699).
// Each body is the pristine `aiStyle == 106` code for that spot, with `this` as `npc`.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle106(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 10600 || id > 10699) return;
		SlotId val;
		switch (id)
		{
			case 10600:
				Lighting.AddLight(npc.Center, 0.5f, 0.1f, 0.3f);
				break;
			case 10601:
				SoundEngine.PlayTrackedSound(SoundID.DD2_EtherianPortalOpen, npc.Center);
				val = SlotId.Invalid;
				npc.localAI[3] = val.ToFloat();
				break;
			case 10602:
				if (SoundEngine.GetActiveSound(SlotId.FromFloat(npc.localAI[3])) == null)
				{
					val = SoundEngine.PlayTrackedSound(SoundID.DD2_EtherianPortalIdleLoop, npc.Center);
					npc.localAI[3] = val.ToFloat();
				}
				break;
			case 10603:
			{
				ActiveSound activeSound2 = SoundEngine.GetActiveSound(SlotId.FromFloat(npc.localAI[3]));
				if (activeSound2 == null)
				{
					val = SoundEngine.PlayTrackedSound(SoundID.DD2_EtherianPortalIdleLoop, npc.Center);
					npc.localAI[3] = val.ToFloat();
				}
				activeSound2 = SoundEngine.GetActiveSound(SlotId.FromFloat(npc.localAI[3]));
				if (activeSound2 != null) activeSound2.Volume = npc.scale;
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle106(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 10600 || id > 10699) return;
		switch (id)
		{
			case 10600:
				result.IntValue = DD2Event.LaneSpawnRate;
				result.BoolValue = B(DD2Event.EnemySpawningIsOnHold);
				break;
			case 10601:
				DD2Event.SpawnMonsterFromGate(npc.Bottom, c.Ints[1] != 0);
				result.BoolValue = B(DD2Event.EnemySpawningIsOnHold);
				InvalidateContext();
				break;
			case 10602:
				result.BoolValue = B(NPC.AnyNPCs(548));
				break;
			case 10603:
			{
				ActiveSound activeSound2 = SoundEngine.GetActiveSound(SlotId.FromFloat(npc.localAI[3]));
				npc.checkDead();
				activeSound2?.Stop();
				InvalidateContext();
				break;
			}
			default:
				return;
		}
		handled = true;
	}
}
