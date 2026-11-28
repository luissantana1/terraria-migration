using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 54 (Brain of Cthulhu), the host side of rust/crates/terraria_rs/src/npc/ai_054.rs (ids 5400..=5499).
// The bodies are the pristine statements of the aiStyle == 54 block (NPC.cs 32648) for the spots that touch statics,
// spawning, sound, gore and dust.
internal static unsafe partial class NpcBridge
{
	private const int Style54ServiceCreepers = 5400, Style54ServiceHostFx = 5401, Style54ServiceEnd = 5402;
	private const int Style54PresentationReveal = 5400;

	static partial void PresentationStyle54(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != Style54PresentationReveal) return;
		SoundEngine.PlaySound(3, (int)npc.position.X, (int)npc.position.Y);
		Gore.NewGore(npc.position, new Vector2((float)Main.rand.Next(-30, 31) * 0.2f, (float)Main.rand.Next(-30, 31) * 0.2f), 392);
		Gore.NewGore(npc.position, new Vector2((float)Main.rand.Next(-30, 31) * 0.2f, (float)Main.rand.Next(-30, 31) * 0.2f), 393);
		Gore.NewGore(npc.position, new Vector2((float)Main.rand.Next(-30, 31) * 0.2f, (float)Main.rand.Next(-30, 31) * 0.2f), 394);
		Gore.NewGore(npc.position, new Vector2((float)Main.rand.Next(-30, 31) * 0.2f, (float)Main.rand.Next(-30, 31) * 0.2f), 395);
		for (int num854 = 0; num854 < 20; num854++)
		{
			Dust.NewDust(npc.position, npc.width, npc.height, 5, (float)Main.rand.Next(-30, 31) * 0.2f, (float)Main.rand.Next(-30, 31) * 0.2f);
		}
		SoundEngine.PlaySound(15, (int)npc.position.X, (int)npc.position.Y, 0);
		handled = true;
	}

	static partial void ServiceStyle54(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style54ServiceCreepers:
			{
				NPC.crimsonBoss = npc.whoAmI;
				int brainOfCthuluCreepersCount = NPC.GetBrainOfCthuluCreepersCount();
				for (int num851 = 0; num851 < brainOfCthuluCreepersCount; num851++)
				{
					float x2 = npc.Center.X;
					float y3 = npc.Center.Y;
					x2 += (float)Main.rand.Next(-npc.width, npc.width);
					y3 += (float)Main.rand.Next(-npc.height, npc.height);
					int num852 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)x2, (int)y3, 267);
					Main.npc[num852].velocity = new Vector2((float)Main.rand.Next(-30, 31) * 0.1f, (float)Main.rand.Next(-30, 31) * 0.1f);
					Main.npc[num852].netUpdate = true;
					// The native side counts creepers from the peer table later in this same call.
					if (num852 >= 0 && num852 < NpcSlots) PackPeer(Main.npc[num852], num852, ref PeerRow(num852));
				}
				InvalidateContext();
				break;
			}
			case Style54ServiceHostFx:
				if ((c.Ints[1] & 1) != 0) SoundEngine.PlaySound(SoundID.Item8, npc.Center);
				if ((c.Ints[1] & 2) != 0) npc.NetUpdateIgnoreSpamLimit();
				break;
			case Style54ServiceEnd:
				NPC.crimsonBoss = npc.whoAmI;
				if (c.Ints[1] != 0) NPC.brainOfGravity = npc.whoAmI;
				if (c.Ints[2] != 0) result.BoolValue = B(Main.player[npc.target].ZoneCrimson);
				break;
			default:
				return;
		}
		handled = true;
	}
}
