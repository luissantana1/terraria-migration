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
	/// Whether it hurts at all, and this one (0 an NPC, 1 a player).
	public static extern bool CanDamage(Projectile projectile);
	/// Whether a pet or minion hurts what it touches.
	public static extern bool Contact(Projectile projectile);
	public static extern bool CanHit(Projectile projectile, int what, int slot);
	/// Whether the two meet: 0 no, 1 yes, -1 as vanilla says.
	public static extern int Meets(Projectile projectile, Microsoft.Xna.Framework.Rectangle own, Microsoft.Xna.Framework.Rectangle target);
	/// The damage of a hit; what it does to the rest of the hit is asked for after it.
	public static extern int ModifyHit(Projectile projectile, NPC npc, int damage, float knockBack, int direction, bool crit);
	public static extern float HitKnockBack();
	public static extern int HitDirection();
	public static extern bool HitCrit();
	/// Used with the right button.
	public static extern bool AltUse(Player player, Item item);
	/// False: its speed does not carry it.
	public static extern bool Moves(Projectile projectile);
	/// Whether it may go away when nobody is near, and whether it may die now that it has no life.
	public static extern bool MayLeave(NPC npc);
	public static extern bool MayDie(NPC npc);
	/// True: the mod has chosen its picture itself.
	public static extern bool NpcFrame(NPC npc);
	/// What takes its life or gives it back, when vanilla's buffs have counted; back comes how much it loses at once.
	public static extern int NpcRegen(NPC npc, int damage);
	/// The same of a player: what hurts, what heals, and what comes by itself with time.
	public static extern void PlayerBadRegen(Player player);
	public static extern void PlayerRegen(Player player);
	public static extern float PlayerNaturalRegen(Player player, float regen);
	public static extern bool NpcCanHit(NPC npc, Player player);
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
	/// Vanilla's numbers are set, before a harder world counts.
	public static extern void NpcBorn(NPC npc, int kind);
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
	/// How it goes on: 1 it only cracks, 2 only dust and sound, 4 it leaves nothing.
	public static extern int HitTile(int x, int y, bool fail, bool effectOnly, bool noItem);
	public static extern void ItemTick(WorldItem item);
	public static extern int GrabRange(Player player, WorldItem item, int range);
	/// True: vanilla does not pull it.
	public static extern bool GrabStyle(Player player, WorldItem item);
	/// False: it is gone and does not come into the bag.
	public static extern bool Pickup(Player player, WorldItem item);
	/// A mod's piece of furniture falls when it cannot stand any more. False: not a mod's.
	public static extern bool FrameTile(int x, int y, int kind);
	public static extern void TileTick(int x, int y);
	public static extern int PickDamage(int kind, int pickPower, int damage);
	public static extern bool UseTile(Player player, int x, int y);
	/// Whether the player may put the object there; `other`: which of its other ways of standing. And: he has.
	public static extern bool MayPlace(Player player, int x, int y, int kind, int style, int way, int other);
	public static extern void Placed(Player player, int x, int y, int kind, int style, int way, int other);
	/// Shift and the left button on a slot. True: vanilla does nothing more.
	public static extern bool ShiftClick(Item[] inv, int context, int slot);
	public static extern void ResetPlayer(Player player);
	public static extern void Equip(Player player, Item item);
	public static extern void EquipPrefix(Player player, Item item);
	public static extern int ClassCrit(Player player, Item item, int crit);
	public static extern float ClassDamage(Player player, Item item, float damage);
	public static extern int ProjectileCrit(Projectile projectile);
	public static extern void PlayerTick(Player player);
	public static extern void PlayerStart(Player player);
	/// `int.MinValue`: he is not hurt.
	public static extern int PlayerHurt(Player player, int damage, int direction, bool quiet);
	public static extern bool PlayerDies(Player player);
	// Plan 84, stage 2: blows. The damage before defense; `int.MinValue`: he is not hurt.
	public static extern int ItemModifyHit(Player player, NPC npc, int damage, float knockBack, int direction, bool crit);
	public static extern int ModifyStrike(NPC npc, int damage, float knockBack, int direction, bool crit, bool fromNet, int owner);
	public static extern int PlayerBlow(Player player, DataStructures.PlayerDeathReason by, int damage, int direction, int cooldown, bool quiet, bool dodgeable);
	public static extern bool PlayerDodges(Player player, int damage, int direction);
	public static extern void PlayerWasHurt(Player player, double damage, int direction, int cooldown, bool after);
	public static extern void PlayerDied(Player player);
	// Stage 5: what is used, opened, lit by a wire and blown up.
	public static extern bool UsesAmmo(Player player, Item weapon);
	public static extern int UseTime(Player player, Item item, int frames);
	public static extern void UseStyle(Player player, Item item, bool hold);
	public static extern void Blade(Player player, Item item, Microsoft.Xna.Framework.Rectangle at);
	public static extern bool MayStrike(Player player, Item item, NPC npc);
	/// The right button on something of a mod in the bag. True: vanilla does nothing more.
	public static extern bool OpenItem(Item[] inv, int context, int slot);
	public static extern bool TileWire(int x, int y);
	public static extern bool TileExplodes(int x, int y);
	/// What a word multiplies: damage, knock-back, use time, size, speed of the shot, mana, value. 1: nothing.
	public static extern float PrefixPart(int prefix, int what);
	/// What a word adds: crit, tag damage, armour penetration.
	public static extern int PrefixCount(int prefix, int what);
	/// The number of a mount: a mod's own, or `Type`.
	public static extern int MountNumber(Mount mount);
	/// The kind of vanilla a number stands for.
	public static extern int MountLike(int kind);
	/// Each tick it is ridden; false: its own code has chosen its picture; its ability; it is left (false: without dust).
	public static extern void MountTick(Mount mount, Player player);
	public static extern bool MountFrame(Mount mount, Player player, int state, Microsoft.Xna.Framework.Vector2 velocity);
	public static extern void MountAbility(Mount mount, Player player, Microsoft.Xna.Framework.Vector2 at, bool on);
	public static extern bool MountOff(Mount mount, Player player);
	public static extern bool MountOn(Mount mount, Player player);
	/// The words an item can get: vanilla's and those of mods.
	public static extern int[] Rolls(Item item, int[] vanilla);
	/// How a townsperson of a mod attacks. Whole: damage, pause, more pause, what it throws, when. Part: knock-back, speed, how much higher it aims, how wide.
	public static extern int TownWhole(NPC npc, int what, int vanilla);
	public static extern float TownPart(NPC npc, int what, float vanilla);
	public static extern bool Marked(int mark, NPC npc, Player player);
	/// Around vanilla's opening of a bag: what mods take out of it and what they add.
	public static extern void EnterBag(Item bag);
	public static extern void LeaveBag(Item bag, Player player, bool opened);
	public static extern bool KeptOut(int item);
	public static extern int BossPotion(NPC npc, int vanilla);
	public static GameContent.ItemDropRules.IItemDropRuleCondition WhenMarked(int mark) => new Mark { mark = mark };
	/// Of these at least one falls: each is tried by itself, and if none came, one of them comes.
	public static GameContent.ItemDropRules.IItemDropRule AtLeastOne(GameContent.ItemDropRules.IItemDropRule[] rules) => new LeastOne(rules);
	/// Whether the player stands at Shimmer as he may stand at water, and whether a recipe that asks for more than vanilla's do may be made here.
	public static extern bool ByShimmer(Player player);
	public static extern bool MayMake(Recipe recipe, Player player);
	// 14c-3c: objects that hold something, doors, banners.
	/// The whole object of a mod at this place stands as the one of vanilla it is like until `LeaveObject`; -1: it is none.
	public static extern int EnterObject(int x, int y);
	public static extern void LeaveObject(int n);
	/// The kind of vanilla a tile's number stands for.
	public static extern int TileLike(int kind);
	/// What the pointer shows over an object of a mod.
	public static extern void PointAt(Player player, int x, int y);
	/// The own number, whatever it wears now.
	public static extern int NpcOwnKind(NPC npc, int id);
	/// From 293 on: the banners of mods' NPCs, which vanilla's lists do not have.
	public static extern int NpcBanner(int npc);
	public static extern int BannerItem(int banner);
	public static extern int BannerNpc(int banner);
	public static extern bool BannerNear(Player player, int banner);
	public static extern int BannerKills(int banner);
	public static extern void BannerKill(int banner, int player);
	/// A player who has joined puts or breaks a container of a mod: the server does it. False: vanilla goes on.
	public static extern bool SendContainer(int x, int y, int kind);
	public static extern bool SendBreak(int x, int y);
	// 14d.
	public static extern bool SpawnNpcs();
	public static extern int SpawnRate(Player player, int rate);
	public static extern int MostSpawns(Player player, int most);
	// 14e: buttons in the talk of townspeople.
	public static extern int Talks();
	public static extern bool TalkHas(int n);
	public static extern string TalkText(int n);
	public static extern void TalkDo(int n);
	// Quality of life (crate::quality). What one is set to: 0 no tombstones, 1 lasting potions, 2 those of the piggy bank, 3 how much farther items are grabbed.
	public static extern int Quality(int what);
	/// What the player set for potions, where one is taken after it was asked for.
	public static extern bool RunsOut(Item item);
	/// Whether a use takes one of the stack: asked once a use, for the item may do something then.
	public static extern bool UsesUp(Player player, Item item);
	/// How many of a mod's item may lie in one place when a file is read.
	public static extern int MostStack(Item item);
	/// Of one kind, with another modifier: whether they stack; both have the better one then.
	public static extern bool StacksWith(Item one, Item other);
	/// What the piggy bank holds and only shows something.
	public static extern void BankItems(Player player);
	/// Whether he goes home by day too.
	public static extern bool GoesHome(NPC npc, int x, int y, int homeX, int homeY);
	/// The kind of the tile that is about to be mined, or -1; and whether it is gone, so that the others of the vein follow.
	public static extern int VeinBefore(Player player, int x, int y);
	public static extern void VeinAfter(Player player, int x, int y, int pick, int kind);
}

/// A drop that comes only after something of a mod has happened in this world.
public class Mark : GameContent.ItemDropRules.IItemDropRuleCondition
{
	public int mark;
	public bool CanDrop(GameContent.ItemDropRules.DropAttemptInfo info) => ModHooks.Marked(mark, info.npc, info.player);
	public bool CanShowItemDropInUI() => true;
	public string GetConditionDescription() => null;
}

/// See `ModHooks.AtLeastOne`. Its rules are `CommonDrop`s.
public class LeastOne : GameContent.ItemDropRules.IItemDropRule, GameContent.ItemDropRules.INestedItemDropRule
{
	public GameContent.ItemDropRules.IItemDropRule[] rules;
	public System.Collections.Generic.List<GameContent.ItemDropRules.IItemDropRuleChainAttempt> ChainedRules { get; private set; }
	public LeastOne(GameContent.ItemDropRules.IItemDropRule[] rules)
	{
		this.rules = rules;
		ChainedRules = new System.Collections.Generic.List<GameContent.ItemDropRules.IItemDropRuleChainAttempt>();
	}
	public bool CanDrop(GameContent.ItemDropRules.DropAttemptInfo info) => true;
	public GameContent.ItemDropRules.ItemDropAttemptResult TryDroppingItem(GameContent.ItemDropRules.DropAttemptInfo info)
	{
		return new GameContent.ItemDropRules.ItemDropAttemptResult { State = GameContent.ItemDropRules.ItemDropAttemptResultState.DidNotRunCode };
	}
	public GameContent.ItemDropRules.ItemDropAttemptResult TryDroppingItem(GameContent.ItemDropRules.DropAttemptInfo info, GameContent.ItemDropRules.ItemDropRuleResolveAction resolveAction)
	{
		bool some = false;
		for (int i = 0; i < rules.Length; i++)
		{
			if (resolveAction(rules[i], info).State == GameContent.ItemDropRules.ItemDropAttemptResultState.Success) some = true;
		}
		if (!some)
		{
			GameContent.ItemDropRules.CommonDrop one = (GameContent.ItemDropRules.CommonDrop)rules[info.rng.Next(rules.Length)];
			GameContent.ItemDropRules.CommonCode.DropItemFromNPC(info.npc, one.itemId, info.rng.Next(one.amountDroppedMinimum, one.amountDroppedMaximum + 1));
		}
		return new GameContent.ItemDropRules.ItemDropAttemptResult { State = GameContent.ItemDropRules.ItemDropAttemptResultState.Success };
	}
	public void ReportDroprates(System.Collections.Generic.List<GameContent.ItemDropRules.DropRateInfo> drops, GameContent.ItemDropRules.DropRateInfoChainFeed ratesInfo)
	{
		for (int i = 0; i < rules.Length; i++) rules[i].ReportDroprates(drops, ratesInfo);
		GameContent.ItemDropRules.Chains.ReportDroprates(ChainedRules, 1f, drops, ratesInfo);
	}
}

/// A button of a mod in the talk with a townsperson.
public class ModTalk : GameContent.NPCInteraction
{
	public int number;
	public override bool Condition() => ModHooks.TalkHas(number);
	public override string GetText() => ModHooks.TalkText(number);
	public override void Interact() => ModHooks.TalkDo(number);
}
