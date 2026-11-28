using Terraria.DataStructures;
using Terraria.GameContent.Tile_Entities;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 92 (target dummy): the host side of rust/crates/terraria_rs/src/npc/ai_092.rs (ids 9200..=9299).
internal static unsafe partial class NpcBridge
{
	private const int Style92PresentationHitSound = 9200;
	private const int Style92ServiceKill = 9200;

	static partial void PresentationStyle92(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != Style92PresentationHitSound) return;
		switch (c.Ints[1])
		{
			case 15: npc.HitSound = SoundID.NPCHit15; break;
			case 16: npc.HitSound = SoundID.NPCHit16; break;
			case 17: npc.HitSound = SoundID.NPCHit17; break;
		}
		handled = true;
	}

	static partial void ServiceStyle92(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != Style92ServiceKill) return;
		npc.HitEffect();
		npc.active = false;
		if (TileEntity.TryGetAt<TETrainingDummy>((int)npc.ai[0], (int)npc.ai[1], out var te))
		{
			te.Deactivate();
		}
		handled = true;
	}
}
