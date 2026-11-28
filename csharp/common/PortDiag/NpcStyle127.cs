using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.GameContent.Events;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 127 (caged pals): the host half of rust/crates/terraria_rs/src/npc/ai_127.rs. Presentation ids
// 12700..12702, service ids 12700..12702; the bodies are pristine NPC.AI_127_Pal with `this` as `npc`.
internal static unsafe partial class NpcBridge
{
	private static Action<NPC> _style127GiveReward;

	private static bool Style127Live(float aiValue)
	{
		int num = (int)aiValue - 1;
		if (num < 0 || num >= Main.maxNPCs) return false;
		return Main.npc[num].active;
	}

	static partial void PresentationStyle127(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 12700 || id > 12799) return;
		switch (id)
		{
			case 12700:
				if (npc.type == 695) SoundEngine.PlaySound(SoundID.PalCattivaPain, npc.Center);
				if (npc.type == 696) SoundEngine.PlaySound(SoundID.PalFoxparksPain, npc.Center);
				break;
			case 12701:
				if (npc.type == 695) SoundEngine.PlaySound(SoundID.PalCattivaJoy, npc.Center);
				if (npc.type == 696) SoundEngine.PlaySound(SoundID.PalFoxparksJoy, npc.Center);
				break;
			case 12702:
				Lighting.AddLight(npc.Center, 0.5f, 0.3f, 0.1f);
				break;
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle127(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 12700 || id > 12799) return;
		switch (id)
		{
			case 12700: // localAI[0] == 0: the floor check and the two spawns
			{
				Point[] spawnPoints = null;
				if (!CultistRitual.CheckFloor2(npc.Center, out spawnPoints))
				{
					npc.life = 0;
					npc.HitEffect();
					npc.active = false;
					result.BoolValue = 0;
					break;
				}
				for (int i = 0; i < 2; i++)
				{
					int num = 111;
					int num2 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), spawnPoints[i].X * 16 + 8, spawnPoints[i].Y * 16 - 48, num);
					npc.ai[1 + i] = num2 + 1;
					Main.npc[num2].ai[3] = -(npc.whoAmI + 1);
					Main.npc[num2].netUpdate = true;
				}
				InvalidateContext();
				result.BoolValue = 1;
				break;
			}
			case 12701:
				result.BoolValue = B(!Style127Live(npc.ai[1]) && !Style127Live(npc.ai[2]));
				break;
			case 12702:
				if (_style127GiveReward == null)
				{
					MethodInfo method = typeof(NPC).GetMethod("AI_127_Pal_GiveRewerd", BindingFlags.Instance | BindingFlags.NonPublic);
					_style127GiveReward = (Action<NPC>)Delegate.CreateDelegate(typeof(Action<NPC>), method);
				}
				_style127GiveReward(npc);
				break;
			default:
				return;
		}
		handled = true;
	}
}
