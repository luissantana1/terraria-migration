using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 43 (Queen Bee, NPC.cs 30412): the host half of rust/crates/terraria_rs/src/npc/ai_043.rs (ids 4300..).
// Bodies are the pristine statements, with `this` as `npc`.
internal static unsafe partial class NpcBridge
{
	private const int Style43PresentationStingerSound = 4300;
	private const int Style43ServiceJungle = 4300, Style43ServiceBee = 4301, Style43ServiceStinger = 4302;

	static partial void PresentationStyle43(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style43PresentationStingerSound:
				SoundEngine.PlaySound(SoundID.Item17, npc.position);
				break;
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle43(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style43ServiceJungle:
			{
				int p = c.Ints[1];
				result.BoolValue = B(p >= 0 && p < Main.player.Length && Main.player[p] != null && Main.player[p].ZoneJungle);
				break;
			}
			case Style43ServiceBee:
			{
				int num685 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), c.Ints[1], c.Ints[3], c.Ints[2]);
				// velocity is a property in this build: normalize a local, as the rewritten NPC.cs does.
				Microsoft.Xna.Framework.Vector2 v = Main.player[npc.target].Center - npc.Center;
				v.Normalize();
				Main.npc[num685].velocity = v;
				NPC nPC3 = Main.npc[num685];
				nPC3.velocity *= 5f;
				Main.npc[num685].CanBeReplacedByOtherNPCs = true;
				Main.npc[num685].localAI[0] = 60f;
				Main.npc[num685].netUpdate = true;
				InvalidateContext();
				break;
			}
			case Style43ServiceStinger:
			{
				int num702 = Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], 719, 11, 0f, Main.myPlayer);
				Main.projectile[num702].timeLeft = 300;
				break;
			}
			default:
				return;
		}
		handled = true;
	}
}
