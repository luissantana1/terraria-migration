namespace Terraria.PortDiag;

// NPC AI style 29 (The Hungry): the host half of rust/crates/terraria_rs/src/npc/ai_029.rs. Presentation 2900,
// services 2900..2902.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle29(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != 2900) return;
		Lighting.AddLight(c.Ints[1], c.Ints[2], 0.3f, 0.2f, 0.1f);
		handled = true;
	}

	static partial void ServiceStyle29(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 2900 || id > 2999) return;
		switch (id)
		{
			case 2900:
			case 2901:
				Style28WofService(id - 2900, ref result);
				break;
			case 2902:
				result.IntValue = npc.GetAttackDamage_ScaledByDifficulty(c.Floats[0]);
				break;
			default:
				return;
		}
		handled = true;
	}
}
