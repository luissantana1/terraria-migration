// The shape of the parts of tModLoader the translator knows: names and types only, no code of it. The translator reads a mod's code against this when the
// real tModLoader.dll is not in refs/, and the test mod is built against it. What is missing here is reported as unknown, never guessed.
#pragma warning disable
using System; using System.Collections.Generic; using Microsoft.Xna.Framework; using Terraria.DataStructures; using Terraria.Audio; using Terraria.ModLoader; using Terraria.GameContent.ItemDropRules; using Terraria.Utilities;

namespace Microsoft.Xna.Framework
{
	public struct Vector2
	{
		public float X, Y; public Vector2(float x, float y) { X = x; Y = y; } public Vector2(float v) { X = Y = v; }
		public static Vector2 Zero => default; public static Vector2 One => default; public static Vector2 UnitX => default; public static Vector2 UnitY => default;
		public float Length() => 0; public float LengthSquared() => 0; public void Normalize() { }
		public static float Distance(Vector2 a, Vector2 b) => 0; public static float DistanceSquared(Vector2 a, Vector2 b) => 0; public static float Dot(Vector2 a, Vector2 b) => 0;
		public static Vector2 Normalize(Vector2 v) => v; public static Vector2 Lerp(Vector2 a, Vector2 b, float t) => a;
		public static Vector2 operator +(Vector2 a, Vector2 b) => a; public static Vector2 operator -(Vector2 a, Vector2 b) => a; public static Vector2 operator -(Vector2 a) => a;
		public static Vector2 operator *(Vector2 a, Vector2 b) => a; public static Vector2 operator *(Vector2 a, float b) => a; public static Vector2 operator *(float a, Vector2 b) => b;
		public static Vector2 operator /(Vector2 a, Vector2 b) => a; public static Vector2 operator /(Vector2 a, float b) => a;
		public static bool operator ==(Vector2 a, Vector2 b) => false; public static bool operator !=(Vector2 a, Vector2 b) => false;
	}
	public struct Vector3 { public float X, Y, Z; public Vector3(float x, float y, float z) { X = x; Y = y; Z = z; } public static Vector3 operator *(Vector3 a, float b) => a; }
	public partial struct Color { public Color(int r, int g, int b) { } public Color(int r, int g, int b, int a) { } public Color(float r, float g, float b) { } public byte R, G, B, A; public static Color White => default; public static Color operator *(Color a, float b) => a; public Vector3 ToVector3() => default; }
	public struct Rectangle { public int X, Y, Width, Height; public Rectangle(int x, int y, int w, int h) { X = x; Y = y; Width = w; Height = h; } }
	public static class MathHelper
	{
		public const float Pi = 3.14159274f, TwoPi = 6.28318548f, PiOver2 = 1.57079637f, PiOver4 = 0.7853982f, E = 2.71828175f;
		public static float Clamp(float v, float a, float b) => 0; public static float Lerp(float a, float b, float t) => 0; public static float ToRadians(float d) => 0; public static float ToDegrees(float r) => 0;
		public static float WrapAngle(float a) => 0; public static float Min(float a, float b) => 0; public static float Max(float a, float b) => 0; public static float Distance(float a, float b) => 0;
	}
}
namespace Terraria.Utilities
{
	public class UnifiedRandom { public int Next() => 0; public int Next(int m) => 0; public int Next(int a, int b) => 0; public double NextDouble() => 0; }
}
namespace Terraria.DataStructures
{
	public interface IEntitySource { } public class EntitySource_ItemUse_WithAmmo : IEntitySource { } public class EntitySource_ItemUse : IEntitySource { } public class EntitySource_Parent : IEntitySource { public EntitySource_Parent(Entity e) { } }
}
namespace Terraria.Audio
{
	public struct SoundStyle { public SoundStyle(string path) { } public float Volume { get; set; } public float Pitch { get; set; } public float PitchVariance { get; set; } }
	public static class SoundEngine { public static object PlaySound(in SoundStyle? s, Vector2? at = null) => null; }
}
namespace Terraria.GameContent.ItemDropRules
{
	public interface IItemDropRule { } public static class ItemDropRule { public static IItemDropRule Common(int item, int chance = 1, int min = 1, int max = 1) => null; public static IItemDropRule NormalvsExpert(int item, int a, int b) => null; }
}
namespace Terraria.ID
{
	public static class RecipeGroupID { public static int Wood, IronBar, Sand, Fragment, Fruit; }
	public static class SoundID { public static readonly SoundStyle Item1, Item8, Item9, Item10, Item14, Item20, Item43, NPCHit1, NPCHit4, NPCDeath1, NPCDeath6, NPCDeath14, Dig; }
}
namespace Terraria
{
	public abstract class Entity
	{
		public int whoAmI, width, height, direction, oldDirection; public bool active, wet, lavaWet; public Vector2 position, velocity, oldPosition, oldVelocity;
		public Vector2 Center { get; set; } public Vector2 Top { get; set; } public Vector2 Bottom { get; set; } public Vector2 Left { get; set; } public Vector2 Right { get; set; } public Vector2 TopLeft { get; set; } public Vector2 Size { get; set; }
		public float Distance(Vector2 o) => 0; public float DistanceSQ(Vector2 o) => 0; public Vector2 DirectionTo(Vector2 o) => default; public Vector2 DirectionFrom(Vector2 o) => default;
		public IEntitySource GetSource_FromThis(string c = null) => null; public IEntitySource GetSource_FromAI(string c = null) => null; public IEntitySource GetSource_Death(string c = null) => null; public IEntitySource GetSource_OnHit(Entity v, string c = null) => null; public IEntitySource GetSource_Misc(string c) => null;
	}
	public partial class Item : Entity
	{
		public int damage, useTime, useAnimation, useStyle, holdStyle, crit, mana, value, rare, maxStack, shoot, useAmmo, ammo, buffType, buffTime, defense, createTile, createWall, placeStyle, healLife, healMana, pick, axe, hammer, lifeRegen, alpha, stack, type, reuseDelay, tileBoost, fishingPole, bait, manaIncrease, ArmorPenetration;
		public float knockBack, scale, shootSpeed; public bool autoReuse, useTurn, consumable, channel, noMelee, noUseGraphic, potion, accessory, vanity, material, expert, master; public SoundStyle? UseSound; public DamageClass DamageType { get; set; }
		public void CloneDefaults(int t) { } public static bool[] staff; public static int buyPrice(int p = 0, int g = 0, int s = 0, int c = 0) => 0; public static int sellPrice(int p = 0, int g = 0, int s = 0, int c = 0) => 0;
	}
	public partial class NPC : Entity
	{
		public int damage, defense, lifeMax, life, aiStyle, type, target, alpha, spriteDirection, lifeRegen, rarity; public float knockBackResist, value, scale, rotation, npcSlots; public float[] ai, localAI; public double frameCounter; public Rectangle frame;
		public bool noGravity, noTileCollide, boss, friendly, townNPC, lavaImmune, dontTakeDamage, netUpdate, HasValidTarget; public SoundStyle? HitSound, DeathSound;
		public void CloneDefaults(int t) { } public void TargetClosest(bool face = true) { } public void AddBuff(int type, int time, bool quiet = false) { } public bool HasBuff(int t) => false;
		public static int NewNPC(IEntitySource s, int x, int y, int type, int start = 0, float ai0 = 0, float ai1 = 0, float ai2 = 0, float ai3 = 0, int target = 255) => 0; public static bool AnyNPCs(int type) => false; public static int CountNPCS(int type) => 0;
		public bool CanBeChasedBy(object attacker = null, bool ignore = false) => false;
		public struct HitInfo { public int Damage, HitDirection; public float Knockback; public bool Crit; public DamageClass DamageType; }
		public int StrikeNPC(HitInfo h, bool fromNet = false, bool noPlayerInteraction = false) => 0;
	}
	public class Projectile : Entity
	{
		public int damage, aiStyle, type, timeLeft, penetrate, alpha, owner, extraUpdates, frame, frameCounter, spriteDirection, localNPCHitCooldown, ArmorPenetration; public float knockBack, rotation, scale, light; public float[] ai, localAI;
		public bool friendly, hostile, tileCollide, ignoreWater, netUpdate, hide, minion, usesLocalNPCImmunity; public DamageClass DamageType { get; set; } public void Kill() { } public void CloneDefaults(int t) { }
		public Terraria.ModLoader.ModProjectile ModProjectile => null; public T GetGlobalProjectile<T>() where T : Terraria.ModLoader.GlobalProjectile => null;
		public static int NewProjectile(IEntitySource s, Vector2 at, Vector2 speed, int type, int damage, float knock, int owner = -1, float ai0 = 0, float ai1 = 0, float ai2 = 0) => 0;
		public static int NewProjectile(IEntitySource s, float x, float y, float sx, float sy, int type, int damage, float knock, int owner = -1, float ai0 = 0, float ai1 = 0, float ai2 = 0) => 0;
		public static Projectile NewProjectileDirect(IEntitySource s, Vector2 at, Vector2 speed, int type, int damage, float knock, int owner = -1, float ai0 = 0, float ai1 = 0, float ai2 = 0) => null;
	}
	public partial class Player : Entity
	{
		public int statLife, statLifeMax2, statMana, statManaMax2, lifeRegen, itemTime, itemAnimation, altFunctionUse, maxMinions, numMinions; public Player.DefenseStat statDefense; public float moveSpeed, maxRunSpeed, jumpSpeedBoost, manaCost, endurance, thorns, itemRotation, wingTime, gravDir; public bool dead, channel, noFallDmg, controlUseItem;
		public struct DefenseStat { public static DefenseStat operator +(DefenseStat a, int b) => a; public static DefenseStat operator -(DefenseStat a, int b) => a; public static implicit operator int(DefenseStat d) => 0; }
		public ref StatModifier GetDamage(DamageClass c) => throw null; public ref float GetCritChance(DamageClass c) => throw null; public ref float GetAttackSpeed(DamageClass c) => throw null; public ref float GetArmorPenetration(DamageClass c) => throw null;
		public void AddBuff(int type, int time, bool quiet = true, bool foodHack = false) { } public bool HasBuff(int t) => false; public void Heal(int n) { } public T GetModPlayer<T>() where T : ModPlayer => null;
		public struct HurtInfo { public int Damage, HitDirection; }
	}
	public class Dust
	{
		public Vector2 position, velocity; public float scale, fadeIn, rotation; public bool noGravity, noLight, active; public int type, alpha; public Color color;
		public static int NewDust(Vector2 at, int w, int h, int type, float sx = 0, float sy = 0, int alpha = 0, Color c = default, float scale = 1) => 0; public static Dust NewDustDirect(Vector2 at, int w, int h, int type, float sx = 0, float sy = 0, int alpha = 0, Color c = default, float scale = 1) => null;
		public static Dust NewDustPerfect(Vector2 at, int type, Vector2? speed = null, int alpha = 0, Color c = default, float scale = 1) => null;
	}
	public static class Lighting { public static void AddLight(Vector2 at, float r, float g, float b) { } public static void AddLight(Vector2 at, Vector3 c) { } public static void AddLight(int x, int y, float r, float g, float b) { } }
	public static class Collision { public static bool CanHitLine(Vector2 a, int aw, int ah, Vector2 b, int bw, int bh) => false; public static bool CanHit(Vector2 a, int aw, int ah, Vector2 b, int bw, int bh) => false; public static bool CanHit(Entity a, Entity b) => false; }
	public partial class Condition { public static readonly Condition NearWater, NearLava, NearHoney, NearShimmer, InGraveyard, InSnow; }
	public class Recipe { public static Recipe Create(int type, int n = 1) => null; public Recipe AddCondition(Condition c) => this; public Recipe AddIngredient(int type, int n = 1) => this; public Recipe AddIngredient<T>(int n = 1) where T : ModItem => this; public Recipe AddRecipeGroup(string g, int n = 1) => this; public Recipe AddRecipeGroup(int g, int n = 1) => this; public Recipe AddTile(int t) => this; public Recipe AddTile<T>() where T : ModTile => this; public Recipe Register() => this; }
	public partial class Main
	{
		public static UnifiedRandom rand; public static Player[] player; public static NPC[] npc; public static Projectile[] projectile; public static Dust[] dust; public static Player LocalPlayer => null; public static int myPlayer, netMode, maxTilesX, maxTilesY, moonPhase; public static int[] projFrames, npcFrameCount;
		public const int maxNPCs = 200, maxPlayers = 255, maxProjectiles = 1000; public static bool dayTime, hardMode, bloodMoon, eclipse, raining; public static bool expertMode => false; public static bool masterMode => false; public static double time, worldSurface, rockLayer; public static Vector2 MouseWorld => default; public static float GlobalTimeWrappedHourly;
		public static Item mouseItem, guideItem; public static bool[] debuff, buffNoSave, buffNoTimeDisplay, tileSolid; public static void NewText(string t, byte r = 255, byte g = 255, byte b = 255) { }
		public static ActiveEntityIterator<NPC> ActiveNPCs => default; public static ActiveEntityIterator<Player> ActivePlayers => default; public static ActiveEntityIterator<Projectile> ActiveProjectiles => default;
	}
	public struct ActiveEntityIterator<T> where T : Entity { public ActiveEntityIterator<T> GetEnumerator() => this; public T Current => null; public bool MoveNext() => false; }
	public static class Utils
	{
		public static Vector2 SafeNormalize(this Vector2 v, Vector2 d) => v; public static float ToRotation(this Vector2 v) => 0; public static Vector2 ToRotationVector2(this float f) => default; public static Vector2 RotatedBy(this Vector2 v, double r, Vector2 c = default) => v; public static Vector2 RotatedByRandom(this Vector2 v, double m) => v;
		public static Vector2 DirectionTo(this Vector2 a, Vector2 b) => a; public static float Distance(this Vector2 a, Vector2 b) => 0;
		public static bool NextBool(this UnifiedRandom r) => false; public static bool NextBool(this UnifiedRandom r, int n) => false; public static bool NextBool(this UnifiedRandom r, int a, int b) => false; public static float NextFloat(this UnifiedRandom r) => 0; public static float NextFloat(this UnifiedRandom r, float m) => 0; public static float NextFloat(this UnifiedRandom r, float a, float b) => 0;
		public static Vector2 NextVector2Unit(this UnifiedRandom r, float s = 0, float n = 6.28318548f) => default; public static Vector2 NextVector2Circular(this UnifiedRandom r, float w, float h) => default; public static Vector2 NextVector2CircularEdge(this UnifiedRandom r, float w, float h) => default;
	}
}
namespace Terraria.ModLoader
{
	public struct StatModifier { public static StatModifier operator +(StatModifier a, float b) => a; public static StatModifier operator -(StatModifier a, float b) => a; public static StatModifier operator *(StatModifier a, float b) => a; public float Flat, Base; }
	public abstract class DamageClass { public static DamageClass Default, Generic, Melee, Ranged, Magic, Summon, Throwing, MeleeNoSpeed, SummonMeleeSpeed; }
	public partial class Mod { public virtual void Load() { } public virtual void Unload() { } public virtual void PostSetupContent() { } } public interface IModType { }
	public abstract class ModType : IModType { public virtual string Name => ""; public Mod Mod => null; public virtual void SetStaticDefaults() { } }
	public abstract class ModTexturedType : ModType { public virtual string Texture => ""; }
	public abstract class ModItem : ModTexturedType
	{
		public Item Item => null; public int Type => 0; public virtual void SetDefaults() { } public virtual void AddRecipes() { } public virtual bool CanUseItem(Player p) => true; public virtual bool? UseItem(Player p) => null; public virtual void HoldItem(Player p) { }
		public virtual bool Shoot(Player p, EntitySource_ItemUse_WithAmmo s, Vector2 at, Vector2 speed, int type, int damage, float knock) => true; public virtual void OnHitNPC(Player p, NPC n, NPC.HitInfo hit, int done) { } public virtual void UpdateAccessory(Player p, bool hide) { } public virtual void UpdateEquip(Player p) { } public virtual bool AltFunctionUse(Player p) => false; public virtual void UpdateInventory(Player p) { }
		public Recipe CreateRecipe(int n = 1) => null;
	}
	public abstract class ModProjectile : ModTexturedType
	{
		public Projectile Projectile => null; public int Type => 0; public int AIType { get; set; } public virtual void SetDefaults() { } public virtual bool PreAI() => true; public virtual void AI() { } public virtual void PostAI() { } public virtual bool PreKill(int left) => true; public virtual void OnKill(int left) { }
		public virtual bool OnTileCollide(Vector2 old) => true; public virtual void OnHitNPC(NPC n, NPC.HitInfo hit, int done) { } public virtual void OnHitPlayer(Player p, Player.HurtInfo info) { } public virtual bool PreDraw(ref Color c) => true;
	}
	public class NPCLoot { public IItemDropRule Add(IItemDropRule r) => r; } public struct NPCSpawnInfo { public Player Player; public int SpawnTileX, SpawnTileY; public bool Water; }
	public abstract partial class ModNPC : ModTexturedType
	{
		public NPC NPC => null; public int Type => 0; public int AIType { get; set; } public int AnimationType { get; set; } public virtual void SetDefaults() { } public virtual bool PreAI() => true; public virtual void AI() { } public virtual void PostAI() { } public virtual float SpawnChance(NPCSpawnInfo i) => 0; public virtual void ModifyNPCLoot(NPCLoot l) { }
		public virtual void HitEffect(NPC.HitInfo h) { } public virtual void OnKill() { } public virtual void OnHitPlayer(Player p, Player.HurtInfo h) { } public virtual void FindFrame(int height) { }
	}
	public abstract class ModBuff : ModTexturedType { public int Type => 0; public virtual void Update(Player p, ref int index) { } public virtual void Update(NPC n, ref int index) { } }
	public abstract partial class ModPlayer : ModType { public Player Player => null; public virtual void ResetEffects() { } public virtual void PreUpdate() { } public virtual void PostUpdateEquips() { } public virtual void UpdateBadLifeRegen() { } public virtual void UpdateLifeRegen() { } public virtual void PostUpdateMiscEffects() { } public virtual void PostUpdate() { } }
	public abstract class ModTile : ModTexturedType { public int Type => 0; }
	public class AutoloadEquip : Attribute { public AutoloadEquip(params EquipType[] t) { } } public enum EquipType { Head, Body, Legs, HandsOn, HandsOff, Back, Front, Shoes, Waist, Wings, Shield, Neck, Face, Beard, Balloon }
	public static partial class ModContent { public static int ItemType<T>() where T : ModItem => 0; public static int ProjectileType<T>() where T : ModProjectile => 0; public static int NPCType<T>() where T : ModNPC => 0; public static int BuffType<T>() where T : ModBuff => 0; public static int TileType<T>() where T : ModTile => 0; }
}
namespace Terraria.ModLoader.Utilities { public class SpawnCondition { public float Chance => 0; public static readonly SpawnCondition Overworld, OverworldDay, OverworldDaySlime, OverworldNight, OverworldNightMonster, Underground, Cavern, Underworld, Corruption, Crimson, SurfaceJungle, UndergroundJungle, OverworldHallow, Ocean, Sky, SolarEclipse, Dungeon; } }
