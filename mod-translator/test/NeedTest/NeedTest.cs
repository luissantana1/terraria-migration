// A mod that needs EmberTest: it names its things. What calls or builds on EmberTest's code must be refused and reported.
using Terraria; using Terraria.ID; using Terraria.ModLoader;

namespace NeedTest
{
	public class NeedTest : Mod { }
	public class ShardStaff : ModItem
	{
		public override void SetDefaults() { Item.width = Item.height = 28; Item.damage = 12; Item.useTime = Item.useAnimation = 25; Item.useStyle = 5; Item.shoot = ModContent.ProjectileType<EmberTest.Projectiles.EmberBolt>(); Item.shootSpeed = 8f; Item.rare = 2; }
		public override void OnHitNPC(Player player, NPC target, NPC.HitInfo hit, int damageDone) { target.AddBuff(ModContent.BuffType<EmberTest.Buffs.Scorched>(), 90); }
		public override void HoldItem(Player player) { player.GetModPlayer<EmberTest.EmberPlayer>().charm = true; }
		public override void AddRecipes() { CreateRecipe().AddIngredient(ModContent.ItemType<EmberTest.Items.EmberShard>(), 7).AddIngredient<EmberTest.Items.EmberBlade>().AddTile(16).Register(); }
	}
	public class BetterBlade : EmberTest.Items.EmberBlade { }
}
