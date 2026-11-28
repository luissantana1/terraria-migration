using Microsoft.Xna.Framework;
using Terraria.Audio;

namespace Terraria.PortDiag;

// NPC AI style 113 (the windy balloon), the host side of rust/crates/terraria_rs/src/npc/ai_113.rs (ids 11300..11399).
internal static unsafe partial class NpcBridge
{
	private static NPC Style113Slave(int i) => i >= 0 && i <= Main.maxNPCs ? Main.npc[i] : null;

	static partial void PresentationStyle113(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != 11300) return;
		SoundEngine.PlaySound(npc.DeathSound, npc.position);
		handled = true;
	}

	static partial void ServiceStyle113(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 11300: // the slave's peer row and wet, the wind
			{
				int i = c.Ints[1];
				Style55RefreshPeer(i);
				NPC slave = i >= 0 && i < NpcSlots ? Main.npc[i] : null;
				result.BoolValue = B(slave != null && slave.wet);
				result.FloatValue = Main.windSpeedTarget;
				handled = true;
				return;
			}
			case 11301: // set the new slime up (the variant rolls were drawn natively)
			{
				NPC slave = Style113Slave(c.Ints[1]);
				if (slave == null) return;
				if (c.Ints[2] != 0) slave.SetDefaults(c.Ints[2]);
				slave.ai[0] = -999f;
				slave.netUpdate = true;
				result.FloatValue = slave.scale;
				Style55RefreshPeer(c.Ints[1]);
				handled = true;
				return;
			}
			case 11302:
			{
				NPC slave = Style113Slave(c.Ints[1]);
				if (slave == null) return;
				slave.position = new Vector2(slave.position.X - c.Floats[0], slave.position.Y);
				handled = true;
				return;
			}
			case 11303:
			{
				NPC slave = Style113Slave(c.Ints[1]);
				if (slave == null) return;
				slave.Center = new Vector2(c.Floats[0], c.Floats[1]);
				slave.velocity = new Vector2(c.Floats[2], c.Floats[3]);
				handled = true;
				return;
			}
			case 11304:
				npc.HitEffect();
				handled = true;
				return;
		}
	}
}
