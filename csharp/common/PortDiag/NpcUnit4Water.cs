using Microsoft.Xna.Framework;
using Terraria.Audio;

namespace Terraria.PortDiag;

// ABI 30 update unit 4 `water` (plans/npc-update-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u4_water.rs. Ids 154000..=154999 (npc_unit_id(4, n)) only.
internal static unsafe partial class NpcBridge
{
	private const int Unit4PresentationSplash = 154000;
	private const int Unit4PresentationDrownBubble = 154001;
	private const int Unit4ServiceAddBuff = 154100;
	private const int Unit4ServiceDelBuff = 154101;

	static partial void PresentationUnit4(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit4PresentationSplash:
				if (npc == null) return;
				Unit4Splash(npc, c.Ints[1], c.Ints[2]);
				handled = true;
				break;
			case Unit4PresentationDrownBubble:
				// CheckDrowning (pristine NPC.cs 96597).
				Dust.NewDust(new Vector2(c.Floats[0], c.Floats[1]), c.Ints[1], 8, 34, 0f, 0f, 0, default, 1.2f);
				handled = true;
				break;
		}
	}

	static partial void ServiceUnit4(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit4ServiceAddBuff:
				if (npc == null) return;
				npc.AddBuff(c.Ints[1], c.Ints[2]);
				handled = true;
				break;
			case Unit4ServiceDelBuff:
				if (npc == null || c.Ints[1] < 0 || c.Ints[1] >= NPC.maxBuffs) return;
				npc.DelBuff(c.Ints[1]);
				handled = true;
				break;
		}
	}

	/// The splash dust of Collision_WaterCollision (pristine NPC.cs 94412-94599), then the sound (style -1: none).
	/// kind: 0 shimmer, 1 honey, 2 water, 3 lava.
	private static void Unit4Splash(NPC npc, int kind, int soundStyle)
	{
		Vector2 at = new Vector2(npc.position.X - 6f, npc.position.Y + (float)(npc.height / 2) - 8f);
		switch (kind)
		{
			case 0:
				for (int i = 0; i < 30; i++)
				{
					int num = Dust.NewDust(at, npc.width + 12, 24, 308);
					Main.dust[num].velocity.Y -= 4f;
					Main.dust[num].velocity.X *= 2.5f;
					Main.dust[num].scale = 0.8f;
					Main.dust[num].noGravity = true;
					switch (Main.rand.Next(6))
					{
						case 0: Main.dust[num].color = new Color(255, 255, 210); break;
						case 1: Main.dust[num].color = new Color(190, 245, 255); break;
						case 2: Main.dust[num].color = new Color(255, 150, 255); break;
						default: Main.dust[num].color = new Color(190, 175, 255); break;
					}
				}
				break;
			case 1:
				for (int i = 0; i < 10; i++)
				{
					int num = Dust.NewDust(at, npc.width + 12, 24, 152);
					Main.dust[num].velocity.Y--;
					Main.dust[num].velocity.X *= 2.5f;
					Main.dust[num].scale = 1.3f;
					Main.dust[num].alpha = 100;
					Main.dust[num].noGravity = true;
				}
				break;
			case 2:
				for (int i = 0; i < 30; i++)
				{
					int num = Dust.NewDust(at, npc.width + 12, 24, Dust.dustWater());
					Main.dust[num].velocity.Y -= 4f;
					Main.dust[num].velocity.X *= 2.5f;
					Main.dust[num].scale *= 0.8f;
					Main.dust[num].alpha = 100;
					Main.dust[num].noGravity = true;
				}
				break;
			case 3:
				for (int i = 0; i < 10; i++)
				{
					int num = Dust.NewDust(at, npc.width + 12, 24, 35);
					Main.dust[num].velocity.Y -= 1.5f;
					Main.dust[num].velocity.X *= 2.5f;
					Main.dust[num].scale = 1.3f;
					Main.dust[num].alpha = 100;
					Main.dust[num].noGravity = true;
				}
				break;
		}
		if (soundStyle >= 0) SoundEngine.PlaySound(19, (int)npc.position.X, (int)npc.position.Y, soundStyle);
	}
}
