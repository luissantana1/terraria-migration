namespace Terraria.Host;

/// The hooks mods can fill (plan 82). By hand in crate::mods; `Pre...` says whether vanilla's own code runs.
public static class ModHooks
{
	public static extern bool PreAI(NPC npc);
	public static extern void PostAI(NPC npc);
	public static extern string ItemKey(int type);
	public static extern void NpcNumbers(NPC npc, int id, int kind);
	public static extern void ProjectileNumbers(Projectile projectile, int kind);
	public static extern void Recipes();
	public static extern void Drops(GameContent.ItemDropRules.ItemDropDatabase drops);
	public static extern int Shop(Chest shop, int type, int num);
	public static extern int ProjectileLike(Projectile projectile, int kind);
	public static extern void EnterProjectile(Projectile projectile);
	public static extern void LeaveProjectile(Projectile projectile);
	public static extern bool PreProjectileAI(Projectile projectile);
	public static extern void PostProjectileAI(Projectile projectile);
	public static extern bool PreKill(Projectile projectile);
	public static extern bool TileCollide(Projectile projectile, Microsoft.Xna.Framework.Vector2 before);
	public static extern void ProjectileHitNPC(Projectile projectile, NPC npc, int damage, float knockBack, bool crit);
	public static extern void ProjectileHitPlayer(Projectile projectile, Player player);
	public static extern bool Shoot(Player player, Item item, Microsoft.Xna.Framework.Vector2 from, float speedX, float speedY, int kind, int damage, float knockBack);
	public static extern bool CanUseItem(Player player, Item item);
	public static extern void UseItem(Player player, Item item);
	public static extern void HoldItem(Player player, Item item);
	public static extern void ItemHitNPC(Player player, Item item, NPC npc, int damage, float knockBack, bool crit);
	public static extern void PlayerBuff(Player player, int slot);
	public static extern void NPCBuff(NPC npc, int slot);
	public static extern int NpcLike(NPC npc, int kind);
	public static extern void NpcMade(NPC npc, int kind);
	/// `like`: as the one of vanilla it is like; else as itself.
	public static extern void EnterNpc(NPC npc, bool like);
	public static extern void LeaveNpc(NPC npc);
	public static extern string NpcKey(int kind);
	/// The kind of vanilla a number stands for.
	public static extern int NpcLikeKind(int kind);
	/// The number of its own head, or 0.
	public static extern int NpcHead(int kind);
	public static extern void NpcHit(NPC npc, int direction, double damage);
	public static extern bool PreLoot(NPC npc);
	public static extern void NpcHitPlayer(NPC npc, Player player);
	/// Null: vanilla says something.
	public static extern string Chat(NPC npc);
	public static extern bool Spawn(NPC.Spawner spawner, Player player, int x, int y);
	/// Who moves in next: `first` when vanilla has somebody.
	public static extern int Arrivals(int first);
	public static extern int Shops();
	public static extern int ShopOwner(int n);
	public static extern bool Marked(int mark);
	public static GameContent.ItemDropRules.IItemDropRuleCondition WhenMarked(int mark) => new Mark { mark = mark };
}

/// A drop that comes only after something of a mod has happened in this world.
public class Mark : GameContent.ItemDropRules.IItemDropRuleCondition
{
	public int mark;
	public bool CanDrop(GameContent.ItemDropRules.DropAttemptInfo info) => ModHooks.Marked(mark);
	public bool CanShowItemDropInUI() => true;
	public string GetConditionDescription() => null;
}
