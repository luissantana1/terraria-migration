// Our own mod of what came with plan 84's stages 2 to 6, one of each: a table of small rules, fixed damage, what is done to a blow at its end, a trail, vines, and a world that is built on.
// It is compiled against the user's own tModLoader, for its shapes and steps are not in `shape/`.
using System; using System.Collections.Generic; using System.Linq; using Microsoft.Xna.Framework; using Terraria; using Terraria.DataStructures; using Terraria.GameContent; using Terraria.GameContent.Generation; using Terraria.GameContent.ItemDropRules; using Terraria.ID; using Terraria.IO; using Terraria.ModLoader; using Terraria.WorldBuilding;

namespace FullTest { public class FullTest : Mod { } }
namespace FullTest.Rules
{
	public interface IItemTweak { bool AppliesTo(Item it); void ApplyTweak(Item it); }
	public class DamageExact : IItemTweak { readonly int damage; public DamageExact(int d) { damage = d; } public bool AppliesTo(Item it) => true; public void ApplyTweak(Item it) { it.damage = damage; if (it.damage < 0) it.damage = 0; } }
	public class UseRatio : IItemTweak { readonly float ratio; public UseRatio(float r) { ratio = r; } public bool AppliesTo(Item it) => true; public void ApplyTweak(Item it) { it.useTime = (int)(it.useTime * ratio); } }
	public interface IShotTweak { bool AppliesTo(Projectile p); void ApplyTweak(Projectile p); }
	public class Pierces : IShotTweak { readonly int n; public Pierces(int n) { this.n = n; } public bool AppliesTo(Projectile p) => true; public void ApplyTweak(Projectile p) { p.penetrate += n; if (p.penetrate < 1) p.penetrate = 1; } }
	public class Local : IShotTweak { readonly int n; public Local(int n) { this.n = n; } public bool AppliesTo(Projectile p) => true; public void ApplyTweak(Projectile p) { p.usesLocalNPCImmunity = true; p.localNPCHitCooldown = n; } }
	public class ItemRules : GlobalItem
	{
		static SortedDictionary<int, IItemTweak[]> all; static IItemTweak[] Do(params IItemTweak[] r) => r; static IItemTweak Damage(int d) => new DamageExact(d);
		public override void Load() { all = new SortedDictionary<int, IItemTweak[]>(); all.Add(ItemID.CopperShortsword, Do(Damage(77), new UseRatio(0.5f))); }
		public override void SetDefaults(Item it) { if (all != null && all.TryGetValue(it.type, out var l)) foreach (var t in l) if (t.AppliesTo(it)) t.ApplyTweak(it); }
	}
	public class ShotRules : GlobalProjectile
	{
		static SortedDictionary<int, IShotTweak[]> all; static IShotTweak[] Twice(int n) { return new IShotTweak[2] { new Pierces(n * 2), new Local(n > 5 ? 1 : n + 6) }; }
		public override void Load() { all = new SortedDictionary<int, IShotTweak[]>(); all.Add(ProjectileID.JestersArrow, Twice(2)); }
		public override void SetDefaults(Projectile p) { if (all != null && all.TryGetValue(p.type, out var l)) foreach (var t in l) if (t.AppliesTo(p)) t.ApplyTweak(p); }
	}
}
namespace FullTest.Things
{
	public class Lash : ModItem { public override void SetDefaults() { Item.damage = 20; Item.DamageType = DamageClass.Melee; Item.width = 20; Item.height = 20; Item.useTime = 20; Item.useAnimation = 20; Item.useStyle = 1; } public override void ModifyWeaponDamage(Player player, ref StatModifier damage) { damage.Base += 4f; damage *= 1.5f; damage.Flat += 3f; } }
	public class Spark : ModProjectile { public override void SetStaticDefaults() { ProjectileID.Sets.TrailCacheLength[Type] = 7; ProjectileID.Sets.TrailingMode[Type] = 2; } public override void SetDefaults() { Projectile.width = 10; Projectile.height = 10; Projectile.friendly = true; Projectile.timeLeft = 60; } public override void AI() { Projectile.ai[1] = Projectile.oldPos.Length + ProjectileID.Sets.TrailCacheLength[Projectile.type]; } }
	/// A pylon of the mod's own, and the item that places it: like Calamity's, with the item and the light said by properties of a class above it, and sold in snow.
	public class EmberPylonItem : ModItem { public override string Texture => "FullTest/Things/Lash"; public override void SetDefaults() { Item.DefaultToPlaceableTile(ModContent.TileType<EmberPylon>()); } }
	public abstract class BasePylon : ModPylon { public abstract int AssociatedItem { get; } public virtual Color LightColor => Color.White; public override void SetStaticDefaults() { Main.tileLighted[Type] = true; Main.tileFrameImportant[Type] = true; RegisterItemDrop(AssociatedItem); } }
	public class EmberPylon : BasePylon
	{
		public override int AssociatedItem => ModContent.ItemType<EmberPylonItem>(); public override Color LightColor => new Color(1f, 0.5f, 0.2f);
		public override NPCShop.Entry GetNPCShopEntry() => new NPCShop.Entry(AssociatedItem, Condition.InSnow);
		public override bool ValidTeleportCheck_NPCCount(TeleportPylonInfo pylonInfo, int defaultNecessaryNPCCount) => true;
	}
	public class GlowVines : ModTile { public override void SetStaticDefaults() { Main.tileCut[Type] = true; Main.tileLavaDeath[Type] = true; AddMapEntry(new Color(40, 160, 90)); } }
	/// Three more with a platinum coin in the piggy bank, four more with one at the third place of the vault.
	public class Saver : ModItem { public override string Texture => "FullTest/Things/Lash"; public override void SetDefaults() { Item.damage = 20; Item.DamageType = DamageClass.Melee; } public override void ModifyWeaponDamage(Player player, ref StatModifier damage) { if (player.bank.item.Any((Item i) => i.type == ItemID.PlatinumCoin)) damage.Flat += 3f; if (player.bank4.item[2].type == ItemID.PlatinumCoin) damage.Flat += 4f; } }
	public class Blunted : ModPlayer { public override void ModifyHurt(ref Player.HurtModifiers modifiers) { modifiers.ModifyHurtInfo += Halve; } void Halve(ref Player.HurtInfo info) { info.Damage = info.Damage / 2 + 1; } }
}
namespace FullTest.Worlds
{
	public class Cells : List<Point> { public int Most; public void Fill(int n) { Most = n; Clear(); for (int i = 0; i < n; i++) Add(new Point(i, n - i)); } }
	public class Paints : GenAction { readonly int color; public Paints(int c) { color = c; } public override bool Apply(Point origin, int x, int y, params object[] args) { if (y == origin.Y + 1) { Tile t = Main.tile[x, y]; t.TileColor = (byte)color; } return UnitApply(origin, x, y, args); } }
	public class Builder : ModSystem
	{
		public override void ModifyWorldGenTasks(List<GenPass> tasks, ref double totalWeight) { int n = tasks.FindIndex(t => t.Name == "Final Cleanup"); if (n != -1) { tasks.Insert(n + 1, new PassLegacy("Full Test", (progress, config) => { progress.Message = "Testing"; Shapes(); if (Main.maxTilesX > 100) return; Main.tile[-5, -5].ClearTile(); })); tasks.Insert(n + 2, new PassLegacy("Broken", (progress, config) => { int[] none = new int[3]; for (int i = 0; i < 9; i++) none[i] = i; })); tasks.Insert(n + 3, new PassLegacy("Full Test 2", (progress, config) => { Cupboard(); Table(); Pool(); })); } }
		static void Shapes()
		{
			Point at = new Point(300, 300); ShapeData all = new ShapeData(); WorldUtils.Gen(at, new Shapes.Rectangle(20, 10), Actions.Chain(new Actions.SetTile(TileID.Iron), new Paints(5), new Actions.PlaceWall(WallID.Wood)).Output(all));
			WorldUtils.Gen(at, new ModShapes.InnerOutline(all), new Actions.SetTile(TileID.Gold)); if (GenVars.structures.CanPlace(new Rectangle(300, 300, 20, 10))) GenVars.structures.AddProtectedStructure(new Rectangle(300, 300, 20, 10), 2);
		}
		static void Cupboard() { for (int x = 340; x < 350; x++) WorldGen.PlaceTile(x, 310, TileID.Stone, true, true); int n = WorldGen.PlaceChest(344, 309); if (n >= 0) { Chest c = Main.chest[n]; c.item[0].SetDefaults(ItemID.Torch); c.item[0].stack = 12; c.item[1].SetDefaults(ModContent.ItemType<Things.Lash>()); } }
		static void Table()
		{
			int[,] t = new int[6, 4]; for (int i = 0; i < t.GetLength(0); i++) for (int j = 0; j < t.GetLength(1); j++) t[i, j] = i * 10 + j; Cells cells = new Cells(); cells.Fill(4); int sum = 0; foreach (Point p in cells) sum += t[p.X, p.Y - 1] + cells[p.X].Y + cells.Most;
			// 0+3, 10+2, 20+1, 30+0 of the table; 4+3+2+1; four times four.
			for (int i = 0; i < sum; i++) { Tile a = Main.tile[400 + i, 300]; a.HasTile = true; a.TileType = TileID.Copper; }
		}
		/// A function inside a function that calls itself, and a tile changed through tModLoader's parts of it.
		static void Pool()
		{
			List<int> stops = new List<int> { 12 }; int found = 0; List<Point> seen = new List<Point>(); Spread(500, 300, seen); found = seen.Count; Tile t = Main.tile[500, 320]; t.Get<TileWallWireStateData>().HasTile = true; t.TileType = (ushort)found;
			void Spread(int x, int y, List<Point> all) { Point p = new Point(x, y); if (x - 500 > stops[0] || y - 300 > 1 || x < 500 || y < 300 || all.Contains(p)) return; all.Add(p); Spread(x + 1, y, all); Spread(x, y + 1, all); Spread(x - 1, y, all); }
		}
	}
}

namespace FullTest.More
{
	/// Rules behind an interface, each a class of its own, which are asked about a blow.
	public interface IResist { bool AppliesTo(NPC n, Projectile p); void Change(NPC n, ref NPC.HitModifiers m); }
	public class ByKind : IResist { public float Much; public int[] Kinds; public ByKind(float much, params int[] kinds) { Much = much; Kinds = kinds; } public bool AppliesTo(NPC n, Projectile p) => Kinds.Contains(p.type); public void Change(NPC n, ref NPC.HitModifiers m) { m.SourceDamage *= Much; } }
	public class ByQuestion : IResist { public delegate bool Asks(Projectile p); public float Much; public Asks Question; public ByQuestion(float much, Asks q) { Much = much; Question = q; } public bool AppliesTo(NPC n, Projectile p) => Question(p); public void Change(NPC n, ref NPC.HitModifiers m) { m.SourceDamage *= Much; } }
	public class Resists : GlobalNPC
	{
		static List<IResist> all; static IResist[] Do(params IResist[] r) => r;
		public override void Load() { all = new List<IResist>(); all.AddRange(Do(new ByKind(0.5f, 5, 6))); all.Add(new ByQuestion(0.25f, Slow)); static bool Slow(Projectile p) { return p.type == 1 && p.ai[0] == 3f; } }
		public override void ModifyHitByProjectile(NPC npc, Projectile p, ref NPC.HitModifiers modifiers) { foreach (IResist r in all) if (r.AppliesTo(npc, p)) r.Change(npc, ref modifiers); }
	}
	/// What it changes of vanilla's buffs.
	public class Buffs : GlobalBuff { public override void Update(int type, Player player, ref int buffIndex) { switch (type) { case BuffID.Swiftness: player.moveSpeed -= 0.1f; return; } } }
	/// A method that its base class only names.
	public abstract class Held : ModProjectile { public override void SetDefaults() { Projectile.width = 8; Projectile.height = 8; Projectile.friendly = true; Projectile.penetrate = -1; } public override string Texture => "FullTest/Things/Spark"; public override void AI() { Hold(); } public abstract void Hold(); }
	public class HeldGun : Held { public override void Hold() { Projectile.ai[0] = 9f; } }
	/// Vanilla's lists: among the pets, and still it hurts.
	public class Biter : Held { public override void SetStaticDefaults() { Main.projPet[Type] = true; ProjectileID.Sets.MinionShot[Type] = true; ProjectileID.Sets.CultistIsResistantTo[Type] = true; } public override bool MinionContactDamage() => true; public override void Hold() { } }
	/// A picture of three frames, and where it is held.
	public class Snack : ModItem { public override string Texture => "FullTest/Things/Lash"; public override void SetStaticDefaults() { Main.RegisterItemAnimation(Type, new DrawAnimationVertical(5, 3)); ItemID.Sets.ItemNoGravity[Type] = true; Item.ResearchUnlockCount = 25; } public override void SetDefaults() { Item.width = 20; Item.height = 20; Item.expert = true; } public override Vector2? HoldoutOffset() => new Vector2(-5f, 2f); }
	public class Only : IItemDropRuleCondition { readonly Func<bool> so; public Only(Func<bool> f) { so = f; } public bool CanDrop(DropAttemptInfo info) => so(); public bool CanShowItemDropInUI() => true; public string GetConditionDescription() => null; }
	public class Grub : ModNPC { public override string Texture => "FullTest/Things/Spark"; public override void SetDefaults() { NPC.width = 10; NPC.height = 10; NPC.lifeMax = 20; NPC.aiStyle = 1; } public override void ModifyNPCLoot(NPCLoot npcLoot) { npcLoot.Add(ItemDropRule.ByCondition(new Only(() => NPC.downedGolemBoss), ItemID.Gel)); npcLoot.Add(ItemDropRule.ByCondition(new Named1(info => info.npc.ai[3] == 5f), ItemID.Amber)); } public override void BossLoot(ref int potionType) { potionType = ItemID.GreaterHealingPotion; } }
	/// What is in a bag, what a new character has, what a boss leaves to heal with.
	public static class Rules1 { public static void AddMore(this ILoot loot, int how) { LeadingConditionRule r = new LeadingConditionRule(new Only(() => NPC.downedGolemBoss)); switch (how) { case 1: r.Add1(ItemID.Gel, 7); break; default: r.Add1(ItemID.Wood, 9); break; } r.OnFailedConditions(new CommonDrop(ItemID.Torch, 1, 4, 4)); loot.Add(r); } static void Add1(this LeadingConditionRule r, int item, int n) { r.OnSuccess(ItemDropRule.Common(item, 1, n, n)); } }
	public class Pouch : ModItem
	{
		static Mod other; public override void Load() { ModLoader.TryGetMod("Nobody", out other); }
		public override string Texture => "FullTest/Things/Lash"; public override void SetDefaults() { Item.width = 20; Item.height = 20; Item.maxStack = 99; } public override bool CanRightClick() => true;
		public override void ModifyItemLoot(ItemLoot loot)
		{
			int[] some = new int[3] { ItemID.CopperBar, ItemID.TinBar, 0 }; some[2] = ModContent.ItemType<Snack>(); loot.Add(ItemDropRule.OneFromOptions(1, some)); loot.AddMore(1); loot.Add(ItemDropRule.CoinsBasedOnNPCValue(NPCID.KingSlime));
			loot.Add(ItemDropRule.ByCondition(new Named1(info => info.player.statLife == 7), ItemID.Ruby)); if (other != null) loot.Add(ItemDropRule.Common(other.Version.Major)); if (other == null) loot.Add(ItemDropRule.Common(ItemID.Bomb, 1, 2, 2));
		}
	}
	public class Named1 : IItemDropRuleCondition { readonly Func<DropAttemptInfo, bool> so; public Named1(Func<DropAttemptInfo, bool> f) { so = f; } public bool CanDrop(DropAttemptInfo info) => so(info); public bool CanShowItemDropInUI() => true; public string GetConditionDescription() => null; }
	public class Given : ModPlayer { public override IEnumerable<Item> AddStartingItems(bool mediumCoreDeath) { if (!mediumCoreDeath) { yield return new Item(ModContent.ItemType<Pouch>(), 2); } } }
	public class OtherBags : GlobalItem
	{
		static IItemDropRule Blades(ItemLoot loot) { foreach (var r in loot.Get(false)) if (r is OneFromOptionsNotScaledWithLuckDropRule o) for (int i = 0; i < o.dropIds.Length; i++) if (o.dropIds[i] == 2585) return r; return null; }
		public override void ModifyItemLoot(Item item, ItemLoot loot) { switch (item.type) { case ItemID.KingSlimeBossBag: loot.Remove(Blades(loot)); loot.Add(ItemDropRule.Common(ItemID.Emerald, 1, 5, 5)); break; } }
	}
	/// What falls: one of several, at least one of several, only in a secret world, all that another one leaves, for each of a list of kinds, for everything.
	public class Digger : ModNPC
	{
		public override string Texture => "FullTest/Things/Spark"; public override void SetDefaults() { NPC.width = 10; NPC.height = 10; NPC.lifeMax = 20; NPC.aiStyle = 1; }
		public override void ModifyNPCLoot(NPCLoot npcLoot)
		{
			npcLoot.Add(ItemDropRule.OneFromOptions(1, ItemID.CopperBar, ItemID.TinBar)); npcLoot.Add(ItemDropRule.AlwaysAtleastOneSuccess(ItemDropRule.Common(ItemID.IronBar, 50, 3, 3), ItemDropRule.Common(ItemID.LeadBar, 50, 3, 3)));
			npcLoot.Add(ItemDropRule.ByCondition(new Terraria.GameContent.ItemDropRules.Conditions.RemixSeed(), ItemID.Ruby)); npcLoot.Add(ItemDropRule.ByCondition(new Terraria.GameContent.ItemDropRules.Conditions.NotRemixSeed(), ItemID.Topaz));
			foreach (IItemDropRule item in Main.ItemDropsDB.GetRulesForNPCID(NPCID.SkeletronHead, includeGlobalDrops: false)) npcLoot.Add(item);
		}
	}
	public static class Sets2 { static readonly SetFactory Factory = new SetFactory(NPCLoader.NPCCount, "FullTest/Sets2", NPCID.Search); public static bool[] Bony = Factory.CreateNamedSet("Bony").Description("bones").RegisterBoolSet(NPCID.Skeleton, NPCID.AngryBones); }
	public class OtherLoot : GlobalNPC
	{
		public override void ModifyNPCLoot(NPC npc, NPCLoot npcLoot) { bool golem = NPC.downedGolemBoss; if (npc.type == NPCID.Harpy && golem) npcLoot.Add(ItemDropRule.Common(ItemID.Topaz)); if (Sets2.Bony[npc.type]) npcLoot.Add(ItemDropRule.Common(ItemID.Amber)); }
		public override void ModifyGlobalLoot(GlobalLoot globalLoot) { LeadingConditionRule r = new LeadingConditionRule(new Named1(info => info.npc.ai[3] == 7f)); r.OnSuccess(ItemDropRule.Common(ItemID.Emerald), hideLootReport: true); globalLoot.Add(r); }
	}
	/// Recipes beside Shimmer, of any food, only in secret worlds, for each of a list; and what is changed in vanilla's.
	public class Kitchen : ModSystem
	{
		static int AnyBar;
		public override void AddRecipeGroups() { RecipeGroup.RegisterGroup("AnyMeal", Meals()); AnyBar = RecipeGroup.RegisterGroup("AnyGoldBar", new RecipeGroup(() => "bar", ItemID.GoldBar, ItemID.PlatinumBar)); }
		static RecipeGroup Meals() { List<int> list = new List<int>(); foreach (KeyValuePair<int, Item> one in ContentSamples.ItemsByType) { Item value = one.Value; if (BuffID.Sets.IsWellFed[value.buffType]) { list.Add(value.type); } } return new RecipeGroup(() => "meal", list.ToArray()); }
		public override void AddRecipes()
		{
			Recipe.Create(ItemID.Amber, 3).AddIngredient(ItemID.Gel, 2).AddCondition(Condition.NearShimmer).Register();
			Recipe.Create(ItemID.Amber, 4).AddRecipeGroup("AnyMeal", 5).AddTile(TileID.WorkBenches).Register();
			Recipe.Create(ItemID.Amber, 5).AddIngredient(ItemID.Gel, 7).AddCondition(Condition.RemixWorld).Register();
			Many(); Edits();
		}
		static void Many() { short[] a = new short[2] { ItemID.Ruby, ItemID.Topaz }; short[] b = a; foreach (short n in b) { Recipe r = Recipe.Create(n); r.AddIngredient(ItemID.Gel, 9); r.Register(); r.DisableDecraft(); } }
		static void Edits()
		{
			Dictionary<Func<Recipe, bool>, Action<Recipe>> all = new Dictionary<Func<Recipe, bool>, Action<Recipe>>();
			all.Add(Of(ItemID.WoodenSword), Off); all.Add(Of(ItemID.Torch), More(ItemID.Ruby, 2)); all.Add(Of(ItemID.EnchantedBoomerang), Boomerang); all.Add(Each(ItemID.AdamantiteHelmet, ItemID.AdamantiteMask), Tile(TileID.MythrilAnvil, TileID.Anvils));
			foreach (Recipe r in Main.recipe) foreach (KeyValuePair<Func<Recipe, bool>, Action<Recipe>> one in all) if (one.Key(r)) one.Value(r);
			static void Off(Recipe r) { r.DisableRecipe(); }
			static Action<Recipe> More(int item, int n = 1) { return (Recipe r) => { r.AddIngredient(item, n); }; }
			static Action<Recipe> Tile(int old, int now) { return (Recipe r) => { int at = r.requiredTile.IndexOf(old); if (at != -1) { r.requiredTile[at] = now; } }; }
			static Func<Recipe, bool> Of(int item) { return (Recipe r) => r.Mod == null && r.HasResult(item); }
			static Func<Recipe, bool> Each(params int[] items) { return (Recipe r) => r.Mod == null && items.Any(r.HasResult); }
		}
		static void Boomerang(Recipe r)
		{
			if (r.createItem.stack < 2) { r.createItem.stack = 2; } r.AddRecipeGroup(AnyBar, 8);
			if (r.requiredItem.Count >= 3) { Item value = r.requiredItem[1]; r.requiredItem[1] = r.requiredItem[2]; r.requiredItem[2] = value; r.requiredItem[2].stack = 6; }
		}
		public override void PostSetupContent() { Shimmers(); }
		static void Shimmers() { int[] to = ItemID.Sets.ShimmerTransformToItem; to[ItemID.Ruby] = ItemID.Topaz; to[ItemID.Gel] = to[ItemID.Ruby]; }
	}
}
