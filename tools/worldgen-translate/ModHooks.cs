namespace Terraria.Host;

/// The hooks mods can fill (plan 82). By hand in crate::mods; `Pre...` says whether vanilla's own code runs.
public static class ModHooks
{
	public static extern bool PreAI(NPC npc);
	public static extern void PostAI(NPC npc);
	public static extern string ItemKey(int type);
	public static extern void NpcNumbers(NPC npc, int id);
	public static extern void ProjectileNumbers(Projectile projectile);
	public static extern void Recipes();
	public static extern void Drops(GameContent.ItemDropRules.ItemDropDatabase drops);
	public static extern int Shop(Chest shop, int type, int num);
}
