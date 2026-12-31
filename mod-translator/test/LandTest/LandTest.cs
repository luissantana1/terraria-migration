// Our own small mod with one of each: a biome its code decides, a mount, words (prefixes) and a townsperson with a shop, a talk and an attack.
using System; using System.Collections.Generic; using System.Linq; using Microsoft.Xna.Framework; using Microsoft.Xna.Framework.Graphics; using Terraria; using Terraria.ID; using Terraria.Localization; using Terraria.ModLoader; using Terraria.Utilities;

namespace LandTest { public class LandTest : Mod { } }
namespace LandTest.Land
{
	public class Counter : ModSystem
	{
		public static int Glade; public override void ResetNearbyTileEffects() { Glade = 0; } public override void TileCountsAvailable(ReadOnlySpan<int> tileCounts) { Glade = tileCounts[2] + tileCounts[6]; }
	}
	/// Where 200 tiles of grass or iron are, by day; and in that one only while the other does not hold.
	public class GladeBiome : ModBiome { public override bool IsBiomeActive(Player player) => Counter.Glade >= 200 && Main.dayTime; }
	public class NightGladeBiome : ModBiome { public override bool IsBiomeActive(Player player) => Counter.Glade >= 200 && !player.InModBiome<GladeBiome>(); }
	public class Walker : ModPlayer { public int glades; public override void PostUpdateEquips() { if (Player.InModBiome<GladeBiome>()) Player.statDefense += 7; if (Player.InModBiome(ModContent.GetInstance<NightGladeBiome>())) Player.statDefense += 11; } }
}
namespace LandTest.Mounts
{
	public class HoverDisc : ModMount
	{
		public override void SetStaticDefaults()
		{
			MountData.buff = ModContent.BuffType<HoverDiscBuff>(); MountData.spawnDust = 6; MountData.runSpeed = 9f; MountData.dashSpeed = 9f; MountData.acceleration = 0.25f; MountData.jumpHeight = 12; MountData.jumpSpeed = 6f; MountData.flightTimeMax = 300; MountData.usesHover = true; MountData.abilityCooldown = 40;
			MountData.totalFrames = 4; MountData.heightBoost = 14; int[] offsets = new int[MountData.totalFrames]; for (int i = 0; i < offsets.Length; i++) { if (i == 3) offsets[i] = 15; else offsets[i] = 12; } offsets[1] = 13; MountData.playerYOffsets = offsets; MountData.playerHeadOffset = MountData.heightBoost; MountData.bodyFrame = 3; MountData.yOffset = 4;
			MountData.standingFrameCount = 2; MountData.standingFrameDelay = 12; MountData.runningFrameCount = 4; MountData.runningFrameDelay = 8; MountData.flyingFrameCount = 2; MountData.flyingFrameDelay = 4; MountData.flyingFrameStart = 2; MountData.inAirFrameCount = 1; MountData.inAirFrameDelay = 12;
		}
		public override void UpdateEffects(Player player) { player.statDefense += 3; if (player.mount._abilityCooldown == 0) player.mount._abilityCooldown = MountData.abilityCooldown; }
		public override bool UpdateFrame(Player mountedPlayer, int state, Vector2 velocity) { if (Math.Abs(velocity.X) > 20f) { mountedPlayer.mount._frame = 3; return false; } return true; }
		public override void SetMount(Player player, ref bool skipDust) { skipDust = true; }
	}
	public class HoverDiscBuff : ModBuff { public override void SetStaticDefaults() { Main.buffNoTimeDisplay[Type] = true; Main.buffNoSave[Type] = true; } public override void Update(Player player, ref int buffIndex) { player.mount.SetMount(ModContent.MountType<HoverDisc>(), player); } }
	public class DiscWhistle : ModItem { public override void SetDefaults() { Item.width = 20; Item.height = 20; Item.useTime = 20; Item.useAnimation = 20; Item.useStyle = 1; Item.noMelee = true; Item.mountType = ModContent.MountType<HoverDisc>(); } }
}
namespace LandTest.Words
{
	public class Hollow : DamageClass { }
	public class HollowKnife : ModItem { public override void SetDefaults() { Item.damage = 12; Item.DamageType = ModContent.GetInstance<Hollow>(); Item.width = 20; Item.height = 20; Item.useTime = 20; Item.useAnimation = 20; Item.useStyle = 1; } }
	public abstract class HollowWord : ModPrefix { public virtual float damageMult => 1f; public virtual int critBonus => 0; public override PrefixCategory Category => PrefixCategory.AnyWeapon; public override bool CanRoll(Item item) => item.CountsAsClass<Hollow>(); public override void SetStats(ref float damageMult, ref float knockbackMult, ref float useTimeMult, ref float scaleMult, ref float shootSpeedMult, ref float manaMult, ref int critBonus) { damageMult = this.damageMult; critBonus = this.critBonus; } }
	public class Eerie : HollowWord { public override float damageMult => 1.12f; public override int critBonus => 4; }
	public class Brisk : ModPrefix
	{
		public static float Bonus = 0.5f; public override PrefixCategory Category => PrefixCategory.Accessory; public override void ApplyAccessoryEffects(Player player) { player.statLifeMax2 += 20; } public override void ModifyValue(ref float valueMult) { valueMult = 1.2f; }
		public override IEnumerable<TooltipLine> GetTooltipLines(Item item) { yield return new TooltipLine(Mod, "Brisk", Language.GetText("Mods.LandTest.Prefixes.BriskTooltip").Format(Bonus * 40f)); }
	}
	public class Gifted : ModPrefix { public override PrefixCategory Category => PrefixCategory.Accessory; public override float RollChance(Item item) => 0f; }
}
namespace LandTest.People
{
	public static class Moods { public static readonly Condition Glade = new Condition(Language.GetText("Mods.LandTest.Glade"), () => Main.LocalPlayer.InModBiome<Land.GladeBiome>()); }
	[AutoloadHead]
	public class Peddler : ModNPC
	{
		public override void SetStaticDefaults() { Main.npcFrameCount[Type] = 25; NPCID.Sets.DangerDetectRange[Type] = 600; NPCID.Sets.AttackType[Type] = 0; NPCID.Sets.AttackTime[Type] = 60; NPCID.Sets.AttackAverageChance[Type] = 20; }
		public override void SetDefaults() { NPC.townNPC = true; NPC.friendly = true; NPC.width = 18; NPC.height = 40; NPC.aiStyle = 7; NPC.damage = 10; NPC.defense = 15; NPC.lifeMax = 250; NPC.HitSound = SoundID.NPCHit1; NPC.DeathSound = SoundID.NPCDeath1; NPC.knockBackResist = 0.5f; AnimationType = 22; }
		public override bool CanTownNPCSpawn(int numTownNPCs) => numTownNPCs >= 1;
		public override List<string> SetNPCNameList() => new List<string> { "Orla", "Tamsin", this.GetLocalizedValue("Name.Odd") };
		public override string GetChat()
		{
			if (Main.LocalPlayer.InModBiome<Land.GladeBiome>()) return this.GetLocalizedValue("Chat.Glade" + Main.rand.Next(1, 3));
			WeightedRandom<string> chat = new WeightedRandom<string>(); chat.Add(this.GetLocalizedValue("Chat.Normal")); if (!Main.dayTime) chat.Add(this.GetLocalizedValue("Chat.Night"), 3); int guide = NPC.FindFirstNPC(22); if (guide != -1) chat.Add(this.GetLocalization("Chat.Guide").Format(Main.npc[guide].GivenName)); return chat;
		}
		public override void SetChatButtons(ref string button, ref string button2) { button = Language.GetTextValue("LegacyInterface.28"); button2 = Language.GetTextValue("Mods.LandTest.Hint"); }
		public override void OnChatButtonClicked(bool firstButton, ref string shopName) { if (firstButton) shopName = "Shop"; else Main.npcChatText = this.GetLocalizedValue("Chat.Hint"); }
		public override void AddShops() { new NPCShop(Type).Add<Mounts.DiscWhistle>().Add(8, Condition.TimeNight).Add<Words.HollowKnife>(Moods.Glade).Add(29, Condition.Hardmode, Condition.NpcIsPresent(22)).Register(); }
		public override void TownNPCAttackStrength(ref int damage, ref float knockback) { damage = 33; knockback = 5f; }
		public override void TownNPCAttackCooldown(ref int cooldown, ref int randExtraCooldown) { cooldown = 20; randExtraCooldown = 10; }
		public override void TownNPCAttackProj(ref int projType, ref int attackDelay) { projType = 48; attackDelay = 1; }
		public override void TownNPCAttackProjSpeed(ref float multiplier, ref float gravityCorrection, ref float randomOffset) { multiplier = 11f; gravityCorrection = 2f; }
	}
	public class Stalls : GlobalNPC { public override void ModifyShop(NPCShop shop) { int npcType = shop.NpcType; Condition full = new Condition(Language.GetText("x"), () => Main.moonPhase == 0 || Main.bloodMoon); if (npcType == 17) { shop.Add<Mounts.DiscWhistle>(full).InsertAfter(8, 965); } } }
	/// Looks for the nearest creature in sight, in the ways mods write it. `ai` and `rotation`: the line is asked for before the distance, which the translator turns around;
	/// `localAI`: through `See`, which it leaves as it is. Both must say the same.
	public class Seeker : ModProjectile
	{
		public override string Texture => "LandTest/Mounts/DiscWhistle";
		public override void SetDefaults() { Projectile.width = 10; Projectile.height = 10; Projectile.friendly = true; Projectile.tileCollide = false; Projectile.timeLeft = 600; }
		public override bool PreDraw(ref Color lightColor) { Texture2D t = ModContent.Request<Texture2D>("LandTest/AFolderWithAVeryLongNameOfItsOwn/AnotherOneThatIsEvenLongerThanThat/ThePictureItself").Value; Main.spriteBatch.Draw(t, new Vector2(100f, 100f), null, lightColor, 0f, new Vector2(t.Width, t.Height) * 0.5f, 1f, SpriteEffects.None, 0f); return false; }
		private static bool See(Vector2 a, Vector2 b) => Collision.CanHit(a, 1, 1, b, 1, 1);
		public override void AI()
		{
			Vector2 c = Projectile.Center; float most = 700f; int found = -1;
			for (int i = 0; i < 200; i++) { NPC n = Main.npc[i]; if (n.CanBeChasedBy() && Collision.CanHit(c, 1, 1, n.Center, 1, 1) && Vector2.Distance(c, n.Center) < most) { most = Vector2.Distance(c, n.Center); found = i; } }
			Projectile.ai[0] = found; most = 700f; found = -1;
			for (int i = 0; i < 200; i++) { NPC n = Main.npc[i]; if (n.CanBeChasedBy() && See(c, n.Center) && Vector2.Distance(c, n.Center) < most) { most = Vector2.Distance(c, n.Center); found = i; } }
			Projectile.localAI[0] = found; most = 700f; found = -1;
			for (int i = 0; i < 200; i++) { NPC n = Main.npc[i]; if (n.CanBeChasedBy(Projectile) && Collision.CanHit(Projectile.Center, 1, 1, n.Center, 1, 1)) { float x = n.position.X + (float)(n.width / 2); float d = Math.Abs(c.X - x) + Math.Abs(c.Y - n.Center.Y); if (d < most) { most = d; found = i; } } }
			Projectile.ai[1] = found; most = 700f; found = -1;
			for (int i = 0; i < 200; i++) { NPC n = Main.npc[i]; if (n.CanBeChasedBy(Projectile) && See(Projectile.Center, n.Center)) { float x = n.position.X + (float)(n.width / 2); float d = Math.Abs(c.X - x) + Math.Abs(c.Y - n.Center.Y); if (d < most) { most = d; found = i; } } }
			Projectile.localAI[1] = found; most = 700f; found = -1;
			for (int i = 0; i < 200; i++) { if (Main.npc[i].CanBeChasedBy()) { float wide = Main.npc[i].width / 2; bool seen = true; if (wide < most && Projectile.friendly) seen = Collision.CanHit(c, 1, 1, Main.npc[i].Center, 1, 1); if ((Vector2.Distance(c, Main.npc[i].Center) < most) & seen) { most = Vector2.Distance(c, Main.npc[i].Center); found = i; } } }
			Projectile.ai[2] = found; most = 700f; found = -1;
			for (int i = 0; i < 200; i++) { if (Main.npc[i].CanBeChasedBy()) { float wide = Main.npc[i].width / 2; bool seen = true; if (wide < most && Projectile.friendly) seen = See(c, Main.npc[i].Center); if ((Vector2.Distance(c, Main.npc[i].Center) < most) & seen) { most = Vector2.Distance(c, Main.npc[i].Center); found = i; } } }
			Projectile.localAI[2] = found; most = 700f; found = -1;
			for (int i = 0; i < 200; i++) { NPC n = Main.npc[i]; if (!n.CanBeChasedBy(null, true) || !Collision.CanHit(c, 1, 1, n.Center, 1, 1) || Vector2.Distance(c, n.Center) >= most) continue; most = Vector2.Distance(c, n.Center); found = i; }
			Projectile.rotation = found;
		}
	}
	/// Says what its maker wrote into it: `Life` and the mark, right after it was made and before its first tick.
	public class Rift : ModProjectile
	{
		public int Life; public int Begun = 3;
		public override string Texture => "LandTest/Mounts/DiscWhistle";
		public override void SetDefaults() { Projectile.width = 10; Projectile.height = 10; Projectile.tileCollide = false; Projectile.scale = 0f; Projectile.timeLeft = Life; }
		public override void AI() { if (Projectile.timeLeft < 45) Projectile.timeLeft = 45; Projectile.ai[0] = Life; Projectile.ai[1] = Begun; Projectile.localAI[0] = Projectile.GetGlobalProjectile<Marks>().Strong ? 1f : 0f; Projectile.localAI[1] = Projectile.GetGlobalProjectile<Marks>().Told; }
	}
	public class Marks : GlobalProjectile
	{
		public bool Strong; public int Told;
		public override bool InstancePerEntity => true;
		public override void OnSpawn(Projectile projectile, Terraria.DataStructures.IEntitySource source) { Told++; }
	}
	public static class Ways { public static T ModProjectile<T>(this Projectile projectile) where T : ModProjectile { return projectile.ModProjectile as T; } }
	/// Makes four rifts: with its kind said and through a number, marked and as they are.
	public class Opener : ModProjectile
	{
		public override string Texture => "LandTest/Mounts/DiscWhistle";
		public override void SetDefaults() { Projectile.width = 10; Projectile.height = 10; Projectile.tileCollide = false; Projectile.timeLeft = 600; }
		public override void AI()
		{
			int kind = ModContent.ProjectileType<Rift>();
			int a = Projectile.NewProjectile(Projectile.GetSource_FromAI(), Projectile.Center, Vector2.Zero, ModContent.ProjectileType<Rift>(), 0, 0f, Main.myPlayer);
			Main.projectile[a].ModProjectile<Rift>().Life = 180; Main.projectile[a].scale = 2f; Main.projectile[a].GetGlobalProjectile<Marks>().Strong = true;
			int b = Projectile.NewProjectile(Projectile.GetSource_FromAI(), Projectile.Center, Vector2.Zero, kind, 0, 0f, Main.myPlayer);
			if (Main.projectile[b].ModProjectile is Rift r) r.Life = 90;
			Main.projectile[b].GetGlobalProjectile<Marks>().Strong = true;
			Projectile.NewProjectile(Projectile.GetSource_FromAI(), Projectile.Center, Vector2.Zero, ModContent.ProjectileType<Rift>(), 0, 0f, Main.myPlayer);
			Projectile.NewProjectile(Projectile.GetSource_FromAI(), Projectile.Center, Vector2.Zero, kind, 0, 0f, Main.myPlayer);
		}
	}
}
