using Microsoft.Xna.Framework;
using Terraria.Audio;

namespace Terraria.PortDiag;

// NPC AI style 4 (Eye of Cthulhu): the host half of rust/crates/terraria_rs/src/npc/ai_004.rs. Presentation ids
// 400..402 and service ids 400..402 (the style 4 block of npc.rs). Every body is the pristine NPC.AI() aiStyle == 4 code
// for that spot, with `this` as `npc`; the Main.rand draws inside them happen here, in the pristine order.
internal static unsafe partial class NpcBridge
{
	private const int Style4PresentationDust = 400, Style4PresentationBurst = 401, Style4PresentationSpinDust = 402;
	private const int Style4ServiceNetSpam = 400, Style4ServiceDamage = 401, Style4ServiceSummon = 402;

	static partial void PresentationStyle4(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style4PresentationDust:
			{
				int num9 = Dust.NewDust(new Vector2(npc.position.X, npc.position.Y + (float)npc.height * 0.25f), npc.width, (int)((float)npc.height * 0.5f), 5, npc.velocity.X, 2f);
				Main.dust[num9].velocity.X *= 0.5f;
				Main.dust[num9].velocity.Y *= 0.1f;
				handled = true;
				return;
			}
			case Style4PresentationBurst:
			{
				SoundEngine.PlaySound(3, (int)npc.position.X, (int)npc.position.Y);
				for (int num35 = 0; num35 < 2; num35++)
				{
					Gore.NewGore(npc.position, new Vector2((float)Main.rand.Next(-30, 31) * 0.2f, (float)Main.rand.Next(-30, 31) * 0.2f), 8);
					Gore.NewGore(npc.position, new Vector2((float)Main.rand.Next(-30, 31) * 0.2f, (float)Main.rand.Next(-30, 31) * 0.2f), 7);
					Gore.NewGore(npc.position, new Vector2((float)Main.rand.Next(-30, 31) * 0.2f, (float)Main.rand.Next(-30, 31) * 0.2f), 6);
				}
				for (int num36 = 0; num36 < 20; num36++)
				{
					Dust.NewDust(npc.position, npc.width, npc.height, 5, (float)Main.rand.Next(-30, 31) * 0.2f, (float)Main.rand.Next(-30, 31) * 0.2f);
				}
				SoundEngine.PlaySound(15, (int)npc.position.X, (int)npc.position.Y, 0);
				handled = true;
				return;
			}
			case Style4PresentationSpinDust:
				Dust.NewDust(npc.position, npc.width, npc.height, 5, (float)Main.rand.Next(-30, 31) * 0.2f, (float)Main.rand.Next(-30, 31) * 0.2f);
				handled = true;
				return;
		}
	}

	static partial void ServiceStyle4(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style4ServiceNetSpam:
				npc.NetUpdateIgnoreSpamLimit();
				handled = true;
				return;
			case Style4ServiceDamage:
			{
				int damage = npc.GetAttackDamage_LerpBetweenFinalValues(c.Floats[0], c.Floats[1]);
				result.IntValue = npc.GetAttackDamage_CappedAtMaster(damage);
				handled = true;
				return;
			}
			case Style4ServiceSummon:
			{
				Vector2 vector2 = new Vector2(c.Floats[0], c.Floats[1]);
				Vector2 vector3 = new Vector2(c.Floats[2], c.Floats[3]);
				if (Main.netMode != 1)
				{
					int num22 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)vector2.X, (int)vector2.Y, 5);
					Main.npc[num22].velocity = new Vector2(vector3.X, vector3.Y); // velocity is a property in the server build
					if (Main.netMode == 2 && num22 < Main.maxNPCs)
					{
						NetMessage.SendData(23, -1, -1, null, num22);
					}
					InvalidateContext();
				}
				if (c.Ints[1] != 0) SoundEngine.PlaySound(3, (int)vector2.X, (int)vector2.Y);
				for (int m = 0; m < 10; m++)
				{
					Dust.NewDust(vector2, 20, 20, 5, vector3.X * 0.4f, vector3.Y * 0.4f);
				}
				handled = true;
				return;
			}
		}
	}
}
