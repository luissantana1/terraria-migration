// A small mod as one writes it for tModLoader; our own, to try the translator on. The last classes do things the translator must refuse and report.
using Microsoft.Xna.Framework; using Terraria; using Terraria.Audio; using Terraria.DataStructures; using Terraria.GameContent.ItemDropRules; using Terraria.ID; using Terraria.ModLoader; using Terraria.ModLoader.Utilities; using System;

namespace EmberTest { public class EmberTest : Mod { } }
namespace EmberTest.Items
{
	public class EmberBlade : ModItem
	{
		public override void SetDefaults()
		{
			Item.damage = 34; Item.DamageType = DamageClass.Melee; Item.width = 32; Item.height = 32; Item.useTime = 20; Item.useAnimation = 20; Item.useStyle = 1; Item.knockBack = 5.5f; Item.value = Item.sellPrice(0, 1, 50); Item.rare = 3; Item.UseSound = SoundID.Item1; Item.autoReuse = true;
			Item.shoot = ModContent.ProjectileType<Projectiles.EmberBolt>(); Item.shootSpeed = 9f;
		}
		public override void OnHitNPC(Player player, NPC target, NPC.HitInfo hit, int damageDone) { target.AddBuff(ModContent.BuffType<Buffs.Scorched>(), 60 * 3); if (hit.Crit) player.Heal(2); }
		public override bool Shoot(Player player, EntitySource_ItemUse_WithAmmo source, Vector2 position, Vector2 velocity, int type, int damage, float knockback)
		{
			for (int i = -1; i <= 1; i++)
			{
				if (i == 0 && Main.rand.NextBool(4)) continue;
				Projectile.NewProjectile(source, position, velocity.RotatedBy(MathHelper.ToRadians(12 * i)), type, damage / 2, knockback, player.whoAmI, i);
			}
			return false;
		}
		public override void AddRecipes() { CreateRecipe().AddIngredient(9, 12).AddRecipeGroup(RecipeGroupID.IronBar, 5).AddIngredient<EmberShard>(3).AddTile(16).Register(); }
	}
	public class EmberShard : ModItem
	{
		public override void SetDefaults() { Item.width = Item.height = 16; Item.maxStack = 9999; Item.value = Item.buyPrice(0, 0, 5); }
		public override void AddRecipes() { Recipe r = CreateRecipe(2); r.AddIngredient(23, 5); r.AddIngredient(8); r.Register(); }
	}
	public class EmberCharm : ModItem
	{
		public override void SetDefaults() { Item.accessory = true; Item.width = 24; Item.height = 24; Item.rare = 2; Item.defense = 2; }
		public override void UpdateAccessory(Player player, bool hideVisual) { player.GetDamage(DamageClass.Melee) += 0.1f; player.statDefense += 1; player.moveSpeed *= 1.05f; player.GetModPlayer<EmberPlayer>().charm = true; }
	}
}
namespace EmberTest.Projectiles
{
	public class EmberBolt : ModProjectile
	{
		private int age; private Vector2 first;
		public override void SetStaticDefaults() { Main.projFrames[Type] = 2; }
		public override void SetDefaults() { Projectile.width = 12; Projectile.height = 12; Projectile.friendly = true; Projectile.DamageType = DamageClass.Melee; Projectile.penetrate = 2; Projectile.timeLeft = 180; Projectile.aiStyle = -1; Projectile.alpha = 50; }
		public override void AI()
		{
			if (age++ == 0) { }
		}
		public override void PostAI()
		{
			age++; if (age == 1) first = Projectile.velocity;
			Projectile.rotation = Projectile.velocity.ToRotation() + MathHelper.PiOver2;
			if (++Projectile.frameCounter >= 6) { Projectile.frameCounter = 0; Projectile.frame = (Projectile.frame + 1) % 2; }
			NPC best = Main.npc[Closest(400f)];
			if (age > 15 && best.active && best.CanBeChasedBy()) { Vector2 want = (best.Center - Projectile.Center).SafeNormalize(Vector2.UnitY) * first.Length(); Projectile.velocity = Vector2.Lerp(Projectile.velocity, want, 0.08f); }
			else Projectile.velocity.Y += 0.05f;
			if (Main.rand.Next(3) == 0) { int d = Dust.NewDust(Projectile.position, Projectile.width, Projectile.height, 6, Projectile.velocity.X * 0.2f, Projectile.velocity.Y * 0.2f, 100, default, 1.3f); Main.dust[d].noGravity = true; Main.dust[d].velocity *= 0.5f; }
			Lighting.AddLight(Projectile.Center, 0.7f, 0.35f, 0.1f);
		}
		private int Closest(float range)
		{
			int found = 0; float far = range * range;
			foreach (NPC n in Main.ActiveNPCs) { if (!n.CanBeChasedBy()) continue; float d = Vector2.DistanceSquared(n.Center, Projectile.Center); if (d < far) { far = d; found = n.whoAmI; } }
			return found;
		}
		public override bool OnTileCollide(Vector2 oldVelocity)
		{
			Projectile.ai[1] += 1f; if (Projectile.ai[1] > 2f) return true;
			if (Projectile.velocity.X != oldVelocity.X) Projectile.velocity.X = -oldVelocity.X * 0.7f; if (Math.Abs(Projectile.velocity.Y - oldVelocity.Y) > float.Epsilon) Projectile.velocity.Y = -oldVelocity.Y * 0.7f; return false;
		}
		public override void OnKill(int timeLeft) { SoundEngine.PlaySound(SoundID.Item10, Projectile.position); for (int i = 0; i < 8; i++) { Dust d = Dust.NewDustDirect(Projectile.position, 12, 12, 6); d.velocity = Main.rand.NextVector2Circular(3f, 3f); d.noGravity = i % 2 == 0; } }
	}
}
namespace EmberTest.Buffs
{
	public class Scorched : ModBuff
	{
		public override void SetStaticDefaults() { Main.debuff[Type] = true; Main.buffNoSave[Type] = true; }
		public override void Update(NPC npc, ref int buffIndex) { npc.lifeRegen -= 16; if (Main.rand.NextBool(3)) Dust.NewDust(npc.position, npc.width, npc.height, 6); }
	}
}
namespace EmberTest
{
	public class EmberPlayer : ModPlayer
	{
		public bool charm; private int glow;
		public override void ResetEffects() { charm = false; }
		public override void PostUpdateEquips() { if (charm && Main.dayTime) Player.lifeRegen += 2; glow = charm ? Math.Min(glow + 1, 60) : 0; if (glow > 30) Lighting.AddLight(Player.Center, new Vector3(0.6f, 0.3f, 0.1f)); }
	}
}
namespace EmberTest.NPCs
{
	public class Cinderling : ModNPC
	{
		private enum State { Wait, Hop, Dash } private int timer;
		public override void SetStaticDefaults() { Main.npcFrameCount[Type] = 2; }
		public override void SetDefaults() { NPC.width = 26; NPC.height = 22; NPC.lifeMax = 80; NPC.damage = 18; NPC.defense = 4; NPC.knockBackResist = 0.6f; NPC.value = 120f; NPC.aiStyle = -1; NPC.HitSound = SoundID.NPCHit1; }
		public override float SpawnChance(NPCSpawnInfo spawnInfo) => SpawnCondition.OverworldNightMonster.Chance * 0.3f;
		public override void ModifyNPCLoot(NPCLoot npcLoot) { npcLoot.Add(ItemDropRule.Common(ModContent.ItemType<Items.EmberShard>(), 1, 1, 3)); npcLoot.Add(ItemDropRule.NormalvsExpert(ModContent.ItemType<Items.EmberCharm>(), 20, 10)); }
		public override void AI()
		{
			NPC.TargetClosest(true); Player player = Main.player[NPC.target]; timer++;
			switch ((State)(int)NPC.ai[0])
			{
				case State.Wait: NPC.velocity.X *= 0.9f; if (timer > 40) { timer = 0; NPC.ai[0] = Main.rand.NextBool(3) ? 2f : 1f; } break;
				case State.Hop: if (timer == 1) { if (Main.mouseItem.type > 0) NPC.ai[3] = 1f; NPC.velocity = new Vector2(3f * NPC.direction, -6f); } if (timer > 50) { timer = 0; NPC.ai[0] = 0f; } break;
				case State.Dash:
					if (timer == 1) { Vector2 to = player.Center - NPC.Center; to.Normalize(); NPC.velocity = to * 7f; if (Main.netMode != 1) Projectile.NewProjectile(NPC.GetSource_FromAI(), NPC.Center, to * 5f, 1, 8, 1f, Main.myPlayer); }
					if (timer > 45) { timer = 0; NPC.ai[0] = 0f; } break;
			}
			NPC.spriteDirection = NPC.direction;
		}
		public override void FindFrame(int frameHeight) { NPC.frameCounter++; NPC.frame.Y = NPC.frameCounter % 20.0 < 10.0 ? 0 : frameHeight; }
		public override void HitEffect(NPC.HitInfo hit) { int n = NPC.life <= 0 ? 20 : 4; while (n-- > 0) Dust.NewDust(NPC.position, NPC.width, NPC.height, 6, hit.HitDirection, -1f); }
	}
	public class Refused : ModNPC
	{
		public override string Texture => "Terraria/Images/NPC_1";
		public override void SetDefaults() { NPC.CloneDefaults(1); NPC.lifeMax = 30; NPC.scale = 1.4f; }
		public override void PostAI() { string s = "life " + NPC.life; Main.NewText(s); }
		public override void FindFrame(int frameHeight) { }
	}
}
