using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 0 (N28-004), the host side of rust/crates/terraria_rs/src/npc/ai_000.rs. Style 0's id block is 0..=99,
// but 0..=49 is the shared block, so its ids start at 50.
internal static unsafe partial class NpcBridge
{
	private const int Style0ServiceBoundTransform = 50, Style0ServiceWaterProbe = 51;

	static partial void ServiceStyle0(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style0ServiceBoundTransform:
				// The talkNPC loop of the aiStyle 0 block (pristine NPC.cs 19884), verbatim.
				for (int i = 0; i < 255; i++)
				{
					if (Main.player[i].active && Main.player[i].talkNPC == npc.whoAmI)
					{
						if (npc.type == 589) npc.AI_000_TransformBoundNPC(i, 588);
						if (npc.type == 105) npc.AI_000_TransformBoundNPC(i, 107);
						if (npc.type == 106) npc.AI_000_TransformBoundNPC(i, 108);
						if (npc.type == 123) npc.AI_000_TransformBoundNPC(i, 124);
						if (npc.type == 354) npc.AI_000_TransformBoundNPC(i, 353);
						if (npc.type == 376) npc.AI_000_TransformBoundNPC(i, 369);
						if (npc.type == 579) npc.AI_000_TransformBoundNPC(i, 550);
					}
				}
				InvalidateContext();
				handled = true;
				return;
			case Style0ServiceWaterProbe:
			{
				// bit 0: in water (or liquid just above the head); bit 1: a solid tile within 12 tiles towards the world centre.
				int answer = 0;
				if (npc.wet || Main.tile[(int)(npc.Center.X / 16f), (int)(npc.position.Y - 4f) / 16].liquid > 0)
				{
					answer = 1;
					int num = 1;
					if (npc.Center.X / 16f > (float)(Main.maxTilesX / 2)) num = -1;
					int num2 = 12;
					int num3 = (int)npc.Center.X / 16;
					int j = (int)npc.Center.Y / 16;
					bool flag = false;
					if (num > 0) { for (int k = num3; k < num3 + num2; k++) if (WorldGen.SolidTile(k, j)) flag = true; }
					else { for (int l = num3; l > num3 - num2; l--) if (WorldGen.SolidTile(l, j)) flag = true; }
					if (flag) answer |= 2;
				}
				result.IntValue = answer;
				handled = true;
				return;
			}
		}
	}
}
