namespace Terraria.Host;

/// The hooks mods can fill (plan 82). By hand in crate::mods; `Pre...` says whether vanilla's own code runs.
public static class ModHooks
{
	public static extern bool PreAI(NPC npc);
	public static extern void PostAI(NPC npc);
	public static extern string ItemKey(int type);
}
