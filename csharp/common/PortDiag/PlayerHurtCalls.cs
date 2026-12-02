using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.Localization;
using Terraria.GameContent.Drawing;
using Terraria.GameContent.UI;
using Terraria.ID;
using Terraria.Audio;
using Terraria.Chat;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.Events;
using Terraria.Graphics.Shaders;
using Terraria.Testing;
using Terraria.IO;
using Terraria.Utilities;

namespace Terraria.PortDiag;

// ABI 35 unit 37 (hurt, KillMe, KillMeForGood, KillMe_DustExplosion) CALLs 720..767 (plans/58, plans/player-abi35-brief.md).
// The native bodies are in rust/crates/terraria_rs/src/player/u37_hurt.rs; the ids are player.rs PLAYER_CALL_HURT_* and
// PLAYER_CALL_KILL_*. Each CALL runs one managed statement (or one statement group: a dust loop, a projectile spawn, a file
// delete) of the pristine method on the real Player, in pristine order. Reflection reaches the private members of Player.
// Args: c.Ints[1..] (the reason is a handle, PlayerItems.cs ArgObjectAt); the result is a bool, an int, or a double / long
// as two ints (result->Ints[0] low, [1] high).

internal static class HurtCall
{
	internal const int HurtAllowShimmerDodge = 720;
	internal const int HurtMysticSashDodge = 722;
	internal const int HurtBrainHeld = 723;
	internal const int HurtNotifyDamage = 724;
	internal const int HurtFootball = 725;
	internal const int HurtSpecialProjectiles = 726;
	internal const int HurtSolarConsume = 728;
	internal const int HurtSolarBurst = 729;
	internal const int HurtPaladinSearch = 730;
	internal const int HurtPaladinLocalHit = 731;
	internal const int HurtPaladinParticle = 732;
	internal const int HurtNetBlock = 733;
	internal const int HurtCombatText = 734;
	internal const int HurtDamageTracker = 735;
	internal const int HurtDismountCheck = 736;
	internal const int HurtRetaliate = 737;
	internal const int HurtPlaySound = 738;
	internal const int HurtBlink = 739;
	internal const int HurtHitDust = 740;
	internal const int HurtStopVanity = 742;
	internal const int KillMeCollectMinions = 743;
	internal const int KillMeTrapAchievement = 744;
	internal const int KillMeDeadmansAchievement = 745;
	internal const int KillMeNotifyDeath = 746;
	internal const int KillMeGravestone = 747;
	internal const int KillMeDeathPosition = 748;
	internal const int KillMeCoins = 749;
	internal const int KillMeSetLostCoins = 849, KillMeMouseItem = 850; // ABI 39 part 3 (native KillMe coins and inventory[58])
	internal const int KillMeTorchGod = 750;
	internal const int KillMeMapFullscreen = 751;
	internal const int KillMeDropItems = 752;
	internal const int KillMeHardcore = 753;
	internal const int KillMeDeathSound = 754;
	internal const int KillMeTenthAnniversary = 755;
	internal const int KillMeRespawnScan = 768;
	internal const int KillMeChildSafety = 757;
	internal const int KillMeDeathText = 758;
	internal const int KillMePvpCoins = 759;
	internal const int KillMeNetDeath = 760;
	internal const int KillMeInventory58 = 761;
	internal const int KillMeTombstone = 762;
	internal const int KillMeSaveToon = 763;
	internal const int KillMePractice = 764;
	internal const int KillMeForGoodCheck = 765;
	internal const int KillMeForGoodDelete = 766;
	internal const int KillDustExplosion = 767;
	// ABI 39 part 4: DropItems as a phase machine (rust player/u37_hurt.rs drop_step); 752 is no longer yielded.
	internal const int KillMeDropTrashTurnToAir = 851, KillMeDropSpawnItem = 852, KillMeDropLoadout = 853, KillMeDropRewardItems = 854, KillMeDropTurnRowToAir = 855;
	// ABI 39 part 4: the KillMe inventory[58] pickup's side effects (rust player/u37_hurt.rs pickup_effect_call); the item is loose row 59.
	internal const int PickupSound = 856, PickupLog = 857, PickupPopup = 858, PickupNotify = 859, PickupLucyAxe = 860;
}

internal static unsafe partial class PlayerBridge
{
	internal const int HurtCallFirst = 720, HurtCallLast = 768;

	private static readonly MethodInfo _allowShimmerDodge = typeof(Player).GetMethod("AllowShimmerDodge", BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _playDeathSound = typeof(Player).GetMethod("PlayDeathSound", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _endTorchGod = typeof(Player).GetMethod("EndOngoingTorchGodEvent", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _respawnTime = typeof(Player).GetMethod("GetRespawnTime", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly FieldInfo _deadmansFrames = typeof(Player).GetField("_framesLeftEligibleForDeadmansChestDeathAchievement", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly FieldInfo _minionRespawner = typeof(Player).GetField("_localMinionRespawner", BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public); // pristine: private static (Player.cs 2993)

	/// The NetworkText of KillMe's death message, from KILL_ME_DEATH_TEXT to KILL_ME_TOMBSTONE of the same death.
	private static NetworkText _deathTextStash;

	private static PlayerDeathReason HurtReason(int handle) => ArgObjectAt(handle) as PlayerDeathReason;

	private static void SetInt(NativePlayerHostResult* result, int value) { result->IntValue = value; }

	private static void SetDouble(NativePlayerHostResult* result, double value)
	{
		long bits = BitConverter.DoubleToInt64Bits(value);
		result->Ints[0] = (int)(bits & 0xFFFFFFFF);
		result->Ints[1] = (int)(bits >> 32);
	}

	private static void SetLong(NativePlayerHostResult* result, long value)
	{
		result->Ints[0] = (int)(value & 0xFFFFFFFF);
		result->Ints[1] = (int)(value >> 32);
	}

	private static double DoubleArg(int lo, int hi) => BitConverter.Int64BitsToDouble((long)(((ulong)(uint)hi << 32) | (uint)lo));

	private static bool ExecuteHurtCall(Player p, int id, ref NativeNpcCommand c, NativePlayerHostResult* result)
	{
		int a1 = c.Ints[1], a2 = c.Ints[2], a3 = c.Ints[3], a4 = c.Ints[4], a5 = c.Ints[5], a6 = c.Ints[6];
		switch (id)
		{
			case HurtCall.HurtAllowShimmerDodge:
			{
				// AllowShimmerDodge(damageSource, cooldownCounter, dodgeable) (pristine 39135, private static).
				bool v = (bool)_allowShimmerDodge.Invoke(null, new object[] { HurtReason(a1), a2, a3 != 0 });
				InvalidateContext();
				SetBool(result, v);
				return true;
			}
						case HurtCall.HurtMysticSashDodge:
				// DoMysticSashDodge after SetImmuneTimeForAllTypes (native): the dust and the gore, then the netcode message.
				SashDodgeEffects(p);
				InvalidateContext();
				return true;
			case HurtCall.HurtBrainHeld:
				SetBool(result, p.brainOfConfusionItem != null && !p.brainOfConfusionItem.IsAir);
				return true;
			case HurtCall.HurtNotifyDamage:
				Main.NotifyOfEvent(GameNotificationType.Damage);
				return true;
			case HurtCall.HurtFootball:
			{
				// if (inventory[i].stack > 0 && inventory[i].type == 4743): spawn the football, clear the slot (hitDirection = a1).
				for (int i = 0; i < 59; i++)
				{
					if (p.inventory[i].stack > 0 && p.inventory[i].type == 4743)
					{
						Projectile.NewProjectile(p.GetProjectileSource_Misc(12), p.Center, new Vector2(-a1 * 4, -6f), 861, 0, 0f, p.whoAmI, 0f, 1f, p.inventory[i].stack);
						p.inventory[i].SetDefaults(0);
						if (i == 58) Main.mouseItem = new Item();
					}
				}
				InvalidateContext();
				return true;
			}
			case HurtCall.HurtSpecialProjectiles:
			{
				// Selected item types 4790, 4788, 4789 deactivate the owned projectiles 879, 877, 878.
				if (p.inventory[p.selectedItem].type == 4790 || p.inventory[p.selectedItem].type == 4788 || p.inventory[p.selectedItem].type == 4789)
				{
					for (int j = 0; j < 1000; j++)
					{
						if (Main.projectile[j].active && Main.projectile[j].owner == p.whoAmI && (Main.projectile[j].type == 879 || Main.projectile[j].type == 877 || Main.projectile[j].type == 878))
						{
							Main.projectile[j].active = false;
						}
					}
					InvalidateContext();
				}
				return true;
			}
						case HurtCall.HurtSolarConsume:
				SetBool(result, p.ConsumeSolarFlare());
				InvalidateContext();
				return true;
			case HurtCall.HurtSolarBurst:
			{
				// The owner's solar flare burst (pristine 38430-38447): a projectile source from the causing entity when there is one.
				PlayerDeathReason damageSource = HurtReason(a1);
				IEntitySource spawnSource = p.GetProjectileSource_SetBonus(1);
				Entity entity = null;
				if (damageSource.TryGetCausingEntity(out entity))
				{
					spawnSource = p.GetProjectileSource_OnHurt(entity, 1);
				}
				int num6 = Projectile.NewProjectile(spawnSource, p.Center.X, p.Center.Y, 0f, 0f, 608, (int)(150f * p.meleeDamage), 15f, Main.myPlayer);
				Main.projectile[num6].netUpdate = true;
				Main.projectile[num6].Kill();
				InvalidateContext();
				return true;
			}
			case HurtCall.HurtPaladinSearch:
			{
				// The nearest other player that can defend with the paladin's shield (pristine 38715-38730).
				int best = -1;
				float num8 = float.MaxValue;
				for (int m = 0; m < 255; m++)
				{
					Player player2 = Main.player[m];
					if (m != p.whoAmI && player2.CanDefendWithPaladinsShield(p.team))
					{
						float num9 = player2.Distance(p.Center);
						if (num9 < num8)
						{
							best = m;
							num8 = num9;
						}
					}
				}
				bool localHit = best >= 0 && ReferenceEquals(Main.player[best], Main.LocalPlayer) && num8 < Player.PaladinsShieldRange;
				result->IntValue = best;
				result->Ints[1] = localHit ? 1 : 0;
				result->Floats[0] = num8;
				return true;
			}
			case HurtCall.HurtPaladinLocalHit:
				// Main.LocalPlayer.Hurt(PlayerDeathReason.ByOther(20), damage, 0, pvp: false, quiet: false, Crit: false, PaladinsShield, dodgeable: false)
				Main.LocalPlayer.Hurt(PlayerDeathReason.ByOther(20), a1, 0, pvp: false, quiet: false, Crit: false, ImmunityCooldownID.PaladinsShield, dodgeable: false);
				InvalidateContext();
				return true;
			case HurtCall.HurtPaladinParticle:
				ParticleOrchestrator.RequestParticleSpawn(clientOnly: true, ParticleOrchestraType.PaladinsShieldHit, new ParticleOrchestraSettings
				{
					PositionInWorld = new Vector2(p.whoAmI, Main.player[a1].whoAmI)
				});
				return true;
			case HurtCall.HurtNetBlock:
			{
				// if (Main.netMode == 1 && whoAmI == Main.myPlayer && !quiet): the knockback and hurt messages (pristine 38812-38819).
				PlayerDeathReason damageSource = HurtReason(a1);
				int damage = a2, hitDirection = a3, cooldownCounter = a6;
				bool crit = a4 != 0, pvp = a5 != 0;
				if (Main.netMode == 1)
				{
					if (!p.noKnockback && hitDirection != 0 && (!p.mount.Active || !p.mount.Cart))
					{
						NetMessage.SendData(13, -1, -1, null, p.whoAmI);
					}
					NetMessage.SendData(16, -1, -1, null, p.whoAmI);
					NetMessage.SendPlayerHurt(p.whoAmI, damageSource, damage, hitDirection, crit, pvp, cooldownCounter);
				}
				return true;
			}
			case HurtCall.HurtCombatText:
			{
				// CombatText.NewText(rect, color, (int)num2, crit) (pristine 38821-38822).
				Color color = a2 != 0 ? CombatText.DamagedFriendlyCrit : CombatText.DamagedFriendly;
				CombatText.NewText(new Rectangle((int)p.position.X, (int)p.position.Y, p.width, p.height), color, a1, a2 != 0);
				return true;
			}
			case HurtCall.HurtDamageTracker:
				p.DamageTracker.AddDamage(HurtReason(a1), a2);
				InvalidateContext();
				return true;
			case HurtCall.HurtDismountCheck:
			{
				// if (sourceProjectileType.HasValue && DismountsPlayersOnHit[...] && mount.Active) mount.TryDismount(this) (pristine 38837).
				int? sourceProjectileType = HurtReason(a1).SourceProjectileType;
				if (sourceProjectileType.HasValue && ProjectileID.Sets.DismountsPlayersOnHit.IndexInRange(sourceProjectileType.Value) && ProjectileID.Sets.DismountsPlayersOnHit[sourceProjectileType.Value] && p.mount.Active)
				{
					p.mount.TryDismount(p);
					InvalidateContext();
				}
				return true;
			}
			case HurtCall.HurtRetaliate:
				RetaliateBlock(p, DoubleArg(a1, a2));
				InvalidateContext();
				return true;
			case HurtCall.HurtPlaySound:
				p.PlayHurtSound();
				InvalidateContext();
				return true;
			case HurtCall.HurtBlink:
				p.eyeHelper.BlinkBecausePlayerGotHurt();
				return true;
			case HurtCall.HurtHitDust:
				HurtDust(p, DoubleArg(a1, a2), a3);
				InvalidateContext();
				return true;
						case HurtCall.HurtStopVanity:
				p.StopVanityActions(true);
				InvalidateContext();
				return true;
			default:
				return ExecuteKillMeCall(p, id, ref c, result);
		}
	}

	/// The retaliate block (pristine 38569-38582 of the owner's Hurt): brain of confusion, star cloak, honeycomb. num2 is the
	/// damage as the block reads it (`(int)num2` in the counts).
	private static void RetaliateBlock(Player p, double num2)
	{
		if (p.brainOfConfusionItem != null && !p.brainOfConfusionItem.IsAir)
		{
			for (int n = 0; n < Main.maxNPCs; n++)
			{
				if (!Main.npc[n].active || Main.npc[n].friendly)
				{
					continue;
				}
				int num11 = 300;
				num11 += (int)num2 * 2;
				if (Main.rand.Next(500) < num11)
				{
					float num12 = (Main.npc[n].Center - p.Center).Length();
					float num13 = Main.rand.Next(200 + (int)num2 / 2, 301 + (int)num2 * 2);
					if (num13 > 500f)
					{
						num13 = 500f + (num13 - 500f) * 0.75f;
					}
					if (num13 > 700f)
					{
						num13 = 700f + (num13 - 700f) * 0.5f;
					}
					if (num13 > 900f)
					{
						num13 = 900f + (num13 - 900f) * 0.25f;
					}
					if (num12 < num13)
					{
						float num14 = Main.rand.Next(90 + (int)num2 / 3, 300 + (int)num2 / 2);
						Main.npc[n].AddBuff(31, (int)num14);
					}
				}
			}
			Projectile.NewProjectile(p.GetProjectileSource_Accessory(p.brainOfConfusionItem), p.Center.X + (float)Main.rand.Next(-40, 40), p.Center.Y - (float)Main.rand.Next(20, 60), p.velocity.X * 0.3f, p.velocity.Y * 0.3f, 565, 0, 0f, p.whoAmI);
		}
		if (p.starCloakItem != null && !p.starCloakItem.IsAir)
		{
			int num15 = 3;
			int type = 726;
			Item item = p.starCloakItem;
			if (p.starCloakItem_starVeilOverrideItem != null)
			{
				item = p.starCloakItem_starVeilOverrideItem;
				type = 725;
			}
			if (p.starCloakItem_beeCloakOverrideItem != null)
			{
				item = p.starCloakItem_beeCloakOverrideItem;
				type = 724;
			}
			if (p.starCloakItem_manaCloakOverrideItem != null)
			{
				item = p.starCloakItem_manaCloakOverrideItem;
				type = 723;
			}
			if (p.starCloakItem_snakeCloakOverrideItem != null)
			{
				item = p.starCloakItem_snakeCloakOverrideItem;
				type = 1133;
			}
			int num16 = 75;
			if (Main.masterMode)
			{
				num16 *= 3;
			}
			else if (Main.expertMode)
			{
				num16 *= 2;
			}
			IEntitySource projectileSource_Accessory = p.GetProjectileSource_Accessory(item);
			if (1 != 0)
			{
				for (int num17 = 0; num17 < num15; num17++)
				{
					float x = p.position.X + (float)Main.rand.Next(-400, 400);
					float y = p.position.Y - (float)Main.rand.Next(500, 800);
					Vector2 vector = new Vector2(x, y);
					float num18 = p.position.X + (float)(p.width / 2) - vector.X;
					float num19 = p.position.Y + (float)(p.height / 2) - vector.Y;
					num18 += (float)Main.rand.Next(-100, 101);
					float num20 = (float)Math.Sqrt(num18 * num18 + num19 * num19);
					num20 = 23f / num20;
					num18 *= num20;
					num19 *= num20;
					Projectile.NewProjectile(projectileSource_Accessory, x, y, num18, num19, type, num16, 5f, p.whoAmI, 0f, p.position.Y);
				}
			}
		}
		if (p.honeyCombItem != null && !p.honeyCombItem.IsAir)
		{
			int num21 = 1;
			if (Main.rand.Next(3) == 0)
			{
				num21++;
			}
			if (Main.rand.Next(3) == 0)
			{
				num21++;
			}
			if (p.strongBees && Main.rand.Next(3) == 0)
			{
				num21++;
			}
			float num22 = 13f;
			if (p.strongBees)
			{
				num22 = 18f;
			}
			if (Main.masterMode)
			{
				num22 *= 2f;
			}
			else if (Main.expertMode)
			{
				num22 *= 1.5f;
			}
			IEntitySource projectileSource_Accessory2 = p.GetProjectileSource_Accessory(p.honeyCombItem);
			for (int num23 = 0; num23 < num21; num23++)
			{
				float speedX = (float)Main.rand.Next(-35, 36) * 0.02f;
				float speedY = (float)Main.rand.Next(-35, 36) * 0.02f;
				Projectile.NewProjectile(projectileSource_Accessory2, p.position.X, p.position.Y, speedX, speedY, p.beeType(), p.beeDamage((int)num22), p.beeKB(0f), Main.myPlayer);
			}
			p.AddBuff(48, 300);
		}
	}

	/// The hurt dust (pristine 38857-38885): `num24` dust puffs of the armor's kind, hitDirection a3.
	private static void HurtDust(Player p, double num24, int hitDirection)
	{
		float num25 = 2 * hitDirection;
		float num26 = 0f;
		for (int num27 = 0; (double)num27 < num24; num27++)
		{
			if (p.stoned)
			{
				Dust.NewDust(p.position, p.width, p.height, 1, num25 + (float)hitDirection * num26 * Main.rand.NextFloat(), -2f);
			}
			else if (p.frostArmor)
			{
				int num28 = Dust.NewDust(p.position, p.width, p.height, 135, num25 + (float)hitDirection * num26 * Main.rand.NextFloat(), -2f);
				Main.dust[num28].shader = GameShaders.Armor.GetSecondaryShader(p.ArmorSetDye(), p);
			}
			else if (p.boneArmor)
			{
				int num29 = Dust.NewDust(p.position, p.width, p.height, 26, num25 + (float)hitDirection * num26 * Main.rand.NextFloat(), -2f);
				Main.dust[num29].shader = GameShaders.Armor.GetSecondaryShader(p.ArmorSetDye(), p);
			}
			else
			{
				Dust.NewDust(p.position, p.width, p.height, 5, num25 + (float)hitDirection * num26 * Main.rand.NextFloat(), -2f);
			}
		}
		InvalidateContext();
	}

	/// KillMe and KillMeForGood and KillMe_DustExplosion CALLs (720..767, the KILL_* ids).
	private static bool ExecuteKillMeCall(Player p, int id, ref NativeNpcCommand c, NativePlayerHostResult* result)
	{
		int a1 = c.Ints[1], a2 = c.Ints[2], a3 = c.Ints[3], a4 = c.Ints[4], a5 = c.Ints[5];
		switch (id)
		{
			case HurtCall.KillMeCollectMinions:
				// _localMinionRespawner.CollectMinionsFor(this) (owner).
				object respawner = _minionRespawner.GetValue(null);
				respawner.GetType().GetMethod("CollectMinionsFor").Invoke(respawner, new object[] { p });
				InvalidateContext();
				return true;
			case HurtCall.KillMeTrapAchievement:
				if (p.trapDebuffSource) AchievementsHelper.HandleSpecialEvent(p, 4);
				return true;
			case HurtCall.KillMeDeadmansAchievement:
				if (Main.myPlayer == p.whoAmI && (int)_deadmansFrames.GetValue(p) > 0) AchievementsHelper.HandleSpecialEvent(p, 23);
				return true;
			case HurtCall.KillMeNotifyDeath:
				if (p.whoAmI == Main.myPlayer) Main.NotifyOfEvent(GameNotificationType.SpawnOrDeath);
				return true;
			case HurtCall.KillMeGravestone:
			{
				PlayerDeathReason damageSource = HurtReason(a1);
				if (p.whoAmI != Main.myPlayer && p.team == Main.LocalPlayer.team && damageSource.SourceProjectileType.HasValue && ProjectileID.Sets.IsAGravestone[damageSource.SourceProjectileType.Value])
				{
					AchievementsHelper.NotifyProgressionEvent(36);
				}
				return true;
			}
			case HurtCall.KillMeDeathPosition:
				p.lastDeathPostion = p.Center;
				p.lastDeathTime = DateTime.Now;
				return true;
			case HurtCall.KillMeSetLostCoins:
				// The owner's side of CALL 749 (pristine 39215-39219): lostCoins and lostCoinString from the native coinsOwned.
				if (Main.myPlayer == p.whoAmI)
				{
					p.lostCoins = (long)(uint)a1 | ((long)a2 << 32);
					p.lostCoinString = Main.ValueToCoins(p.lostCoins);
				}
				return true;
			case HurtCall.KillMeMouseItem:
				// The owner's side of CALL 761 (pristine 39329-39332): Main.mouseItem = inventory[58] (native wrote the row).
				if (Main.myPlayer == p.whoAmI) Main.mouseItem = p.inventory[58];
				return true;
			case HurtCall.KillMeCoins:
			{
				long coinsOwned = Utils.CoinsCount(out var _, p.inventory);
				if (Main.myPlayer == p.whoAmI)
				{
					p.lostCoins = coinsOwned;
					p.lostCoinString = Main.ValueToCoins(p.lostCoins);
				}
				SetLong(result, coinsOwned);
				return true;
			}
			case HurtCall.KillMeTorchGod:
				if (Main.myPlayer == p.whoAmI) _endTorchGod.Invoke(p, null);
				return true;
			case HurtCall.KillMeMapFullscreen:
				if (Main.myPlayer == p.whoAmI) Main.mapFullscreen = false;
				return true;
			case HurtCall.KillMeDropItems:
				p.DropItems(a1 != 0);
				InvalidateContext();
				return true;
			case HurtCall.KillMeDropTrashTurnToAir:
				// trashItem.TurnToAir() (pristine 55094).
				p.trashItem.TurnToAir();
				InvalidateContext();
				return true;
			case HurtCall.KillMeDropSpawnItem:
				// Item.NewItem of one dropped stack (pristine TryDroppingSingleItem 55159-55164): the velocity is f0, f1; the
				// args are x, y, width, height, type, stack, prefix (ints[1..7]). The rng draws inside NewItem stay in order.
				Item.NewItem(velocity: new Vector2(c.Floats[0], c.Floats[1]), source: p.GetItemSource_Death(), X: a1, Y: a2, Width: a3, Height: a4, type: a5, stack: c.Ints[6], noBroadcast: false, prefix: c.Ints[7]);
				InvalidateContext();
				return true;
			case HurtCall.KillMeDropLoadout:
				// loadouts[a1].TryDroppingItems(this, itemSource_Death) (pristine 55143-55147).
				p.Loadouts[a1].TryDroppingItems(p, p.GetItemSource_Death());
				InvalidateContext();
				return true;
			case HurtCall.KillMeDropRewardItems:
				// The managed reward reset (pristine 55129-55137): SetDefaults(3507), Prefix(-1) for slots 0, 1 (3509) and 2 (3506).
				p.inventory[0].SetDefaults(3507);
				p.inventory[0].Prefix(-1);
				p.inventory[1].SetDefaults(3509);
				p.inventory[1].Prefix(-1);
				p.inventory[2].SetDefaults(3506);
				p.inventory[2].Prefix(-1);
				InvalidateContext();
				return true;
			case HurtCall.PickupSound:
				SoundEngine.PlaySound(a1);
				return true;
			case HurtCall.PickupLog:
				// GetItemLogger.Add(inv, slot, context, count): inv is the void vault (bank4) or the inventory (pristine 39846, 39893).
				Player.GetItemLogger.Add(a1 != 0 ? p.bank4.item : p.inventory, a2, a3, a4);
				return true;
			case HurtCall.PickupPopup:
				// PopupText.NewText(RegularItemPickup or ItemPickupToVoidContainer, newItem, Center, count, noStack: false, longText).
				PopupText.NewText(a3 != 0 ? PopupTextContext.ItemPickupToVoidContainer : PopupTextContext.RegularItemPickup, ItemAtRow(p, 59, 0), p.Center, a1, noStack: false, a2 != 0);
				return true;
			case HurtCall.PickupNotify:
				// AchievementsHelper.NotifyItemPickup(this, returnItem[, count]) (pristine 39851, 39857).
				if (a1 != 0) AchievementsHelper.NotifyItemPickup(p, ItemAtRow(p, 59, 0), a2);
				else AchievementsHelper.NotifyItemPickup(p, ItemAtRow(p, 59, 0));
				return true;
			case HurtCall.PickupLucyAxe:
				// LucyAxeMessage.Create(PickedUp, Top, (0, -7)) (pristine 39971).
				LucyAxeMessage.Create(LucyAxeMessage.MessageSource.PickedUp, p.Top, new Vector2(0f, -7f));
				return true;
			case HurtCall.KillMeDropTurnRowToAir:
				// The managed TurnToAir of one item row (the native defaults had no copy): the row's Item object.
				ItemAtRow(p, a1, 0).TurnToAir();
				InvalidateContext();
				return true;
			case HurtCall.KillMeHardcore:
				if (Main.myPlayer == p.whoAmI && p.difficulty == 2) p.HardcoreDeathPenalty();
				return true;
			case HurtCall.KillMeDeathSound:
				_playDeathSound.Invoke(p, null);
				return true;
			case HurtCall.KillMeTenthAnniversary:
				TenthAnniversaryDeath(p);
				InvalidateContext();
				return true;
			case HurtCall.KillMeRespawnScan:
			{
				// GetRespawnTime's scans (pristine 39483-39494 and 39470-39480): ints[0] AnyBossHindersRespawnTime(), ints[1] an
				// active player other than this one (the getGoodWorld branch).
				bool boss = false;
				for (int i = 0; i < Main.maxNPCs && !boss; i++)
				{
					NPC nPC = Main.npc[i];
					if (nPC.active && nPC.type != 395 && (nPC.boss || nPC.type == 13 || nPC.type == 14 || nPC.type == 15) && (Math.Abs(p.Center.X - nPC.Center.X) + Math.Abs(p.Center.Y - nPC.Center.Y) < 4000f || nPC.interactedWithPlayerLocally))
					{
						boss = true;
					}
				}
				bool other = false;
				for (int i = 0; i < 255 && !other; i++)
				{
					if (i != p.whoAmI && Main.player[i].active) other = true;
				}
				result->Ints[0] = boss ? 1 : 0;
				result->Ints[1] = other ? 1 : 0;
				return true;
			}
			case HurtCall.KillMeChildSafety:
				SetBool(result, ChildSafety.Disabled);
				return true;
			case HurtCall.KillMeDeathText:
			{
				NetworkText deathText = HurtReason(a1).GetDeathText(p.name);
				ChatHelper.BroadcastChatMessage(deathText, new Color(225, 25, 25));
				_deathTextStash = deathText;
				return true;
			}
			case HurtCall.KillMePvpCoins:
				if (p.difficulty == 0 || p.difficulty == 3)
				{
					if (a1 != 0) p.lostCoins = 0L;
					else p.lostCoins = p.DropCoins();
					p.lostCoinString = Main.ValueToCoins(p.lostCoins);
					InvalidateContext();
				}
				return true;
			case HurtCall.KillMeNetDeath:
				if (Main.netMode == 1 && p.whoAmI == Main.myPlayer)
				{
					NetMessage.SendPlayerDeath(p.whoAmI, HurtReason(a5), (int)DoubleArg(a2, a3), a4, a1 != 0);
				}
				return true;
			case HurtCall.KillMeInventory58:
				if (!p.inventory[58].IsAir)
				{
					p.inventory[58] = p.GetItem(p.inventory[58], GetItemSettings.ReturnItemFromSlot);
				}
				if (Main.myPlayer == p.whoAmI)
				{
					Main.mouseItem = p.inventory[58];
				}
				InvalidateContext();
				return true;
			case HurtCall.KillMeTombstone:
				p.DropTombstone((long)(uint)a1 | ((long)a2 << 32), _deathTextStash, a3);
				InvalidateContext();
				return true;
			case HurtCall.KillMeSaveToon:
				if (Main.myPlayer == p.whoAmI)
				{
					try
					{
						WorldGen.saveToonWhilePlaying();
					}
					catch
					{
					}
				}
				return true;
			case HurtCall.KillMePractice:
				if (DebugOptions.PracticeMode)
				{
					ChatHelper.DisplayMessage(p.DamageTracker.GetReport(HurtReason(a1)), ChatColors.World, byte.MaxValue);
				}
				return true;
			case HurtCall.KillMeForGoodCheck:
				SetBool(result, !Main.ActivePlayerFileData.ServerSideCharacter);
				return true;
			case HurtCall.KillMeForGoodDelete:
			{
				// if (!ServerSideCharacter) { delete the player file and its .bak; Main.ActivePlayerFileData = new PlayerFileData(); }
				PlayerFileData activePlayerFileData = Main.ActivePlayerFileData;
				bool isCloudSave = activePlayerFileData.IsCloudSave;
				if (FileUtilities.Exists(Main.playerPathName, isCloudSave))
				{
					FileUtilities.Delete(Main.playerPathName, isCloudSave);
				}
				if (FileUtilities.Exists(Main.playerPathName + ".bak", isCloudSave))
				{
					FileUtilities.Delete(Main.playerPathName + ".bak", isCloudSave);
				}
				Main.ActivePlayerFileData = new PlayerFileData();
				return true;
			}
			case HurtCall.KillDustExplosion:
				DustExplosion(p, a1);
				InvalidateContext();
				return true;
			default:
				return false;
		}
	}

	/// The tenth anniversary world's dust and gore (pristine 39367-39394 of KillMe).
	private static void TenthAnniversaryDeath(Player p)
	{
		if (!Main.tenthAnniversaryWorld) return;
		for (int i = 0; i < 85; i++)
		{
			int type = Main.rand.Next(139, 143);
			int num = Dust.NewDust(new Vector2(p.position.X, p.position.Y), p.width, p.height, type, 0f, -10f, 0, default, 1.2f);
			Main.dust[num].velocity.X += (float)Main.rand.Next(-50, 51) * 0.01f;
			Main.dust[num].velocity.Y += (float)Main.rand.Next(-50, 51) * 0.01f;
			Main.dust[num].velocity.X *= 1f + (float)Main.rand.Next(-50, 51) * 0.01f;
			Main.dust[num].velocity.Y *= 1f + (float)Main.rand.Next(-50, 51) * 0.01f;
			Main.dust[num].velocity.X += (float)Main.rand.Next(-50, 51) * 0.05f;
			Main.dust[num].velocity.Y += (float)Main.rand.Next(-50, 51) * 0.05f;
			Main.dust[num].scale *= 1f + (float)Main.rand.Next(-30, 31) * 0.01f;
		}
		for (int j = 0; j < 40; j++)
		{
			int type2 = Main.rand.Next(276, 283);
			int num2 = Gore.NewGore(p.position, new Vector2(0f, -10f), type2);
			Main.gore[num2].velocity.X += (float)Main.rand.Next(-50, 51) * 0.01f;
			Main.gore[num2].velocity.Y += (float)Main.rand.Next(-50, 51) * 0.01f;
			Main.gore[num2].velocity.X *= 1f + (float)Main.rand.Next(-50, 51) * 0.01f;
			Main.gore[num2].velocity.Y *= 1f + (float)Main.rand.Next(-50, 51) * 0.01f;
			Main.gore[num2].scale *= 1f + (float)Main.rand.Next(-20, 21) * 0.01f;
			Main.gore[num2].velocity.X += (float)Main.rand.Next(-50, 51) * 0.05f;
			Main.gore[num2].velocity.Y += (float)Main.rand.Next(-50, 51) * 0.05f;
		}
	}

	/// KillMe_DustExplosion (pristine 39416-39446): 100 dust puffs of the armor's kind, hitDirection a1.
	private static void DustExplosion(Player p, int hitDirection)
	{
		int num = 100;
		float num2 = 1f;
		float num3 = 1f;
		int num4 = 0;
		for (int i = 0; i < num; i++)
		{
			if (p.stoned)
			{
				Dust.NewDust(p.position, p.width, p.height, 1, 2 * hitDirection, -2f);
				continue;
			}
			if (p.frostArmor)
			{
				int num5 = Dust.NewDust(p.position, p.width, p.height, 135, 2 * hitDirection, -2f);
				Main.dust[num5].shader = GameShaders.Armor.GetSecondaryShader(p.ArmorSetDye(), p);
				continue;
			}
			if (p.boneArmor)
			{
				int num6 = Dust.NewDust(p.position, p.width, p.height, 26, 2 * hitDirection, -2f);
				Main.dust[num6].shader = GameShaders.Armor.GetSecondaryShader(p.ArmorSetDye(), p);
				continue;
			}
			int num7 = Dust.NewDust(p.position, p.width, p.height, 5, 2 * hitDirection, -2f);
			Main.dust[num7].velocity *= num2;
			Main.dust[num7].scale *= num3;
			Main.dust[num7].fadeIn *= num4;
		}
	}

	/// Pristine DoMysticSashDodge (Player.cs 38416-38478) without its first statement (SetImmuneTimeForAllTypes, native).
	private static void SashDodgeEffects(Player p)
	{
		for (int i = 0; i < 50; i++)
		{
			Dust dust = Dust.NewDustDirect(p.position, p.width, p.height, 267, 0f, 0f, 255, default, (float)Main.rand.Next(10, 26) * 0.1f);
			dust.noLight = true;
			dust.noGravity = true;
			dust.velocity *= 2.5f;
			dust.velocity.Y -= 0.5f;
			dust.velocity.Y--;
			dust.fadeIn = 0.7f + 1.3f * Main.rand.NextFloat();
			dust.scale = 0.7f + 1.3f * Main.rand.NextFloat();
			dust.color = Color.Lerp(new Color(90, 0, 255), new Color(40, 0, 255), Main.rand.NextFloat());
			dust.alpha = 200;
			dust.position.Y += 5f;
			Dust dust2 = Dust.CloneDust(dust);
			dust2.noLight = true;
			dust2.noGravity = true;
			dust2.scale *= 0.35f;
			dust2.fadeIn *= 0.35f;
			dust2.color = Color.White;
		}
		int minValue = 11;
		int maxValue = 14;
		int alpha = 100;
		int num = Gore.NewGore(new Vector2(p.position.X + (float)(p.width / 2) - 24f, p.position.Y + (float)(p.height / 2) - 24f), default, Main.rand.Next(minValue, maxValue));
		Main.gore[num].scale = 1.5f;
		Main.gore[num].velocity.X = (float)Main.rand.Next(-50, 51) * 0.01f;
		Main.gore[num].velocity.Y = (float)Main.rand.Next(-50, 51) * 0.01f;
		Main.gore[num].velocity *= 0.4f;
		Main.gore[num].alpha = alpha;
		num = Gore.NewGore(new Vector2(p.position.X + (float)(p.width / 2) - 24f, p.position.Y + (float)(p.height / 2) - 24f), default, Main.rand.Next(minValue, maxValue));
		Main.gore[num].scale = 1.5f;
		Main.gore[num].velocity.X = 1.5f + (float)Main.rand.Next(-50, 51) * 0.01f;
		Main.gore[num].velocity.Y = 1.5f + (float)Main.rand.Next(-50, 51) * 0.01f;
		Main.gore[num].velocity *= 0.4f;
		Main.gore[num].alpha = alpha;
		num = Gore.NewGore(new Vector2(p.position.X + (float)(p.width / 2) - 24f, p.position.Y + (float)(p.height / 2) - 24f), default, Main.rand.Next(minValue, maxValue));
		Main.gore[num].scale = 1.5f;
		Main.gore[num].velocity.X = -1.5f - (float)Main.rand.Next(-50, 51) * 0.01f;
		Main.gore[num].velocity.Y = 1.5f + (float)Main.rand.Next(-50, 51) * 0.01f;
		Main.gore[num].velocity *= 0.4f;
		Main.gore[num].alpha = alpha;
		num = Gore.NewGore(new Vector2(p.position.X + (float)(p.width / 2) - 24f, p.position.Y + (float)(p.height / 2) - 24f), default, Main.rand.Next(minValue, maxValue));
		Main.gore[num].scale = 1.5f;
		Main.gore[num].velocity.X = 1.5f + (float)Main.rand.Next(-50, 51) * 0.01f;
		Main.gore[num].velocity.Y = -1.5f - (float)Main.rand.Next(-50, 51) * 0.01f;
		Main.gore[num].velocity *= 0.4f;
		Main.gore[num].alpha = alpha;
		num = Gore.NewGore(new Vector2(p.position.X + (float)(p.width / 2) - 24f, p.position.Y + (float)(p.height / 2) - 24f), default, Main.rand.Next(minValue, maxValue));
		Main.gore[num].scale = 1.5f;
		Main.gore[num].velocity.X = -1.5f - (float)Main.rand.Next(-50, 51) * 0.01f;
		Main.gore[num].velocity.Y = -1.5f - (float)Main.rand.Next(-50, 51) * 0.01f;
		Main.gore[num].velocity *= 0.4f;
		Main.gore[num].alpha = alpha;
		if (p.whoAmI == Main.myPlayer)
		{
			NetMessage.SendData(62, -1, -1, null, p.whoAmI, 5f);
		}
	}
}
