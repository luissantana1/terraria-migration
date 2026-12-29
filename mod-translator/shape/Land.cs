// What biomes, mounts, words (prefixes) and townspeople of a mod stand on; the rest of tModLoader.cs.
#pragma warning disable
using System; using System.Collections.Generic; using Microsoft.Xna.Framework; using Terraria.Localization; using Terraria.ModLoader;

namespace Terraria.Utilities { public class WeightedRandom<T> { public WeightedRandom() { } public void Add(T element, double weight = 1) { } public T Get() => default; public static implicit operator T(WeightedRandom<T> w) => default; } }
namespace Terraria.ID { public class NPCID { public class Sets { public static int[] AttackType, AttackTime, AttackAverageChance, DangerDetectRange, ExtraFramesCount, AttackFrameCount; } } public class MountID { } }
namespace Terraria
{
	public partial class NPC { public bool homeless; public string GivenName { get; set; } public static bool downedBoss1, downedBoss3, downedMoonlord; public static int FindFirstNPC(int type) => 0; }
	public partial class Condition { public Condition(LocalizedText text, Func<bool> when) { } public static readonly Condition Hardmode, DownedSkeletron, DownedEyeOfCthulhu, TimeNight, BloodMoon; public static Condition NpcIsPresent(int type) => null; }
	public partial class Main { public static string npcChatText; }
	public partial class Player { public Mount mount; public bool InModBiome<T>() where T : ModBiome => false; public bool InModBiome(ModBiome b) => false; public bool HasItem(int type) => false; }
	public partial class Item { public int mountType; public bool CountsAsClass<T>() where T : DamageClass => false; }
	public class Mount
	{
		public bool Active => false; public int Type => 0; public int _frame, _abilityCooldown, _frameExtra, _flyTime; public float _frameCounter, _frameExtraCounter, _fatigue; public bool _aiming; public float RunSpeed => 0; public void SetMount(int m, Player p, bool faceLeft = false) { } public void Dismount(Player p) { }
		public class MountData
		{
			public int buff, spawnDust, abilityCooldown, abilityChargeMax, abilityDuration, flightTimeMax, fatigueMax, jumpHeight, totalFrames, heightBoost, playerHeadOffset, bodyFrame, xOffset, yOffset, playerXOffset, textureWidth, textureHeight, standingFrameCount, standingFrameDelay, standingFrameStart, runningFrameCount, runningFrameDelay, runningFrameStart;
			public int flyingFrameCount, flyingFrameDelay, flyingFrameStart, inAirFrameCount, inAirFrameDelay, inAirFrameStart, idleFrameCount, idleFrameDelay, idleFrameStart, swimFrameCount, swimFrameDelay, swimFrameStart; public int[] playerYOffsets;
			public float runSpeed, dashSpeed, swimSpeed, acceleration, jumpSpeed, fallDamage; public bool spawnDustNoGravity, blockExtraJumps, usesHover, constantJump, emitsLight, idleFrameLoop;
		}
	}
}
namespace Terraria.ModLoader
{
	public interface ILocalizedModType : IModType { string LocalizationCategory { get; } }
	public static class ILocalizedModTypeExtensions { public static string GetLocalizedValue(this ILocalizedModType self, string suffix) => ""; public static LocalizedText GetLocalization(this ILocalizedModType self, string suffix, Func<string> make = null) => null; }
	public class AutoloadHead : Attribute { }
	public abstract class ModBiome : ModType { public int Type => 0; public virtual bool IsBiomeActive(Player player) => false; public virtual int Music => -1; }
	public abstract class ModMount : ModTexturedType { public int Type => 0; public Mount.MountData MountData => null; public virtual void UpdateEffects(Player player) { } public virtual bool UpdateFrame(Player mountedPlayer, int state, Vector2 velocity) => true; public virtual void UseAbility(Player player, Vector2 mousePosition, bool toggleOn) { } public virtual void SetMount(Player player, ref bool skipDust) { } public virtual void Dismount(Player player, ref bool skipDust) { } }
	public enum PrefixCategory { Melee, Ranged, Magic, AnyWeapon, Accessory, Custom } public class TooltipLine { public bool IsModifier, IsModifierBad; public TooltipLine(Mod mod, string name, string text) { } }
	public abstract class ModPrefix : ModType, ILocalizedModType { public string LocalizationCategory => "Prefixes"; public int Type => 0; public virtual PrefixCategory Category => PrefixCategory.Custom; public virtual void SetStats(ref float damageMult, ref float knockbackMult, ref float useTimeMult, ref float scaleMult, ref float shootSpeedMult, ref float manaMult, ref int critBonus) { } public virtual float RollChance(Item item) => 1; public virtual bool CanRoll(Item item) => true; public virtual void ModifyValue(ref float valueMult) { } public virtual void ApplyAccessoryEffects(Player player) { } public virtual IEnumerable<TooltipLine> GetTooltipLines(Item item) => null; }
	public class NPCShop { public int NpcType => 0; public NPCShop(int npc, string name = "Shop") { } public NPCShop Add(int item, params Condition[] when) => this; public NPCShop Add<T>(params Condition[] when) where T : ModItem => this; public NPCShop InsertAfter(int target, int item, params Condition[] when) => this; public void Register() { } }
	public abstract partial class ModNPC : ILocalizedModType { public string LocalizationCategory => "NPCs"; public virtual bool CanTownNPCSpawn(int numTownNPCs) => false; public virtual List<string> SetNPCNameList() => null; public virtual string GetChat() => ""; public virtual void SetChatButtons(ref string button, ref string button2) { } public virtual void OnChatButtonClicked(bool firstButton, ref string shopName) { } public virtual void AddShops() { } public virtual void TownNPCAttackStrength(ref int damage, ref float knockback) { } public virtual void TownNPCAttackCooldown(ref int cooldown, ref int randExtraCooldown) { } public virtual void TownNPCAttackProj(ref int projType, ref int attackDelay) { } public virtual void TownNPCAttackProjSpeed(ref float multiplier, ref float gravityCorrection, ref float randomOffset) { } }
	public abstract partial class ModSystem { public virtual void ResetNearbyTileEffects() { } public virtual void TileCountsAvailable(ReadOnlySpan<int> tileCounts) { } }
	public abstract partial class GlobalNPC { public virtual void ModifyShop(NPCShop shop) { } }
	public static partial class ModContent { public static int MountType<T>() where T : ModMount => 0; public static int PrefixType<T>() where T : ModPrefix => 0; }
}
