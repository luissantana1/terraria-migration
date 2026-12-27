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
	/// A mod's tile gets the number of the one it is like; its own is returned, or -1.
	public static extern int EnterTile(Tile tile);
	public static extern void LeaveTile(Tile tile, int own);
	public static extern int EnterTileAt(int x, int y);
	public static extern void LeaveTileAt(int x, int y, int own);
	public static extern int EnterWall(Tile tile);
	public static extern void LeaveWall(Tile tile, int own);
	/// The item, -1: none, 0: as vanilla says.
	public static extern int TileDrop(Tile tile, bool whole);
	public static extern int WallDrop(Tile tile);
	public static extern void TileBroken(int x, int y, int kind);
	/// A mod's piece of furniture falls when it cannot stand any more. False: not a mod's.
	public static extern bool FrameTile(int x, int y, int kind);
	public static extern void TileTick(int x, int y);
	public static extern int PickDamage(int kind, int pickPower, int damage);
	public static extern bool UseTile(Player player, int x, int y);
	public static extern void ResetPlayer(Player player);
	public static extern void Equip(Player player, Item item);
	public static extern void EquipPrefix(Player player, Item item);
	public static extern int ClassCrit(Player player, Item item, int crit);
	public static extern float ClassDamage(Player player, Item item, float damage);
	public static extern int ProjectileCrit(Projectile projectile);
	public static extern void PlayerTick(Player player);
	/// `int.MinValue`: he is not hurt.
	public static extern int PlayerHurt(Player player, int damage, int direction, bool quiet);
	public static extern bool PlayerDies(Player player);
	/// What a word multiplies: damage, knock-back, use time, size, speed of the shot, mana, value. 1: nothing.
	public static extern float PrefixPart(int prefix, int what);
	/// What a word adds: crit, tag damage, armour penetration.
	public static extern int PrefixCount(int prefix, int what);
	/// The number of a mount: a mod's own, or `Type`.
	public static extern int MountNumber(Mount mount);
	/// The kind of vanilla a number stands for.
	public static extern int MountLike(int kind);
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
