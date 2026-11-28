namespace Terraria.PortDiag;

// NPC AI style 58 (Pumpking), the host side of rust/crates/terraria_rs/src/npc/ai_058.rs (ids 5800..5899).
internal static unsafe partial class NpcBridge
{
	private const int Style58PresentationLight = 5800;
	private const int Style58ServiceSpawnHands = 5800;

	static partial void PresentationStyle58(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != Style58PresentationLight) return;
		Lighting.AddLight(npc.Center, 0.4f, 0.4f, 0.2f);
		handled = true;
	}

	static partial void ServiceStyle58(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (c.Ints[0] != Style58ServiceSpawnHands) return;
		int num929 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)npc.Center.X, (int)npc.Center.Y, 328, npc.whoAmI);
		Main.npc[num929].ai[0] = -1f;
		Main.npc[num929].ai[1] = npc.whoAmI;
		Main.npc[num929].target = npc.target;
		Main.npc[num929].netUpdate = true;
		num929 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)npc.Center.X, (int)npc.Center.Y, 328, npc.whoAmI);
		Main.npc[num929].ai[0] = 1f;
		Main.npc[num929].ai[1] = npc.whoAmI;
		Main.npc[num929].ai[3] = 150f;
		Main.npc[num929].target = npc.target;
		Main.npc[num929].netUpdate = true;
		InvalidateContext();
		handled = true;
	}
}
