using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.Chat;
using Terraria.GameContent;
using Terraria.GameContent.Events;
using Terraria.ID;
using Terraria.Localization;

namespace Terraria.PortDiag;

// ABI 30 update unit 6 `strike` (plans/npc-update-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u6_strike.rs. Ids 156000..=156999 (npc_unit_id(6, n)) only.
// Line numbers are pristine NPC.cs.
internal static unsafe partial class NpcBridge
{
	private const int Unit6CombatText = 156000, Unit6Gore346 = 156001, Unit6HitSound = 156002, Unit6SkeletronTaunt = 156003, Unit6DeathSound = 156004;
	private const int Unit6Interaction = 156100, Unit6WakeLocalAi0 = 156101, Unit6TownPartner = 156102, Unit6Damage = 156103, Unit6HitEffectAllWof = 156104,
		Unit6CheckDeadOther = 156105, Unit6StrikePhaseChange = 156106, Unit6LadyBugKilled = 156107, Unit6MoonLordTrueEye = 156108, Unit6StingerExplosion = 156109,
		Unit6GoodWorldHands = 156110, Unit6NoSpawnCycle = 156111, Unit6TownDeath = 156112, Unit6Clothier = 156113, Unit6PrioritizedReset = 156114,
		Unit6EowLastSegment = 156115, Unit6DestroyerLootPosition = 156116, Unit6DeathProgress = 156117;

	private static FieldInfo _noSpawnCycleField;

	private static bool Unit6NpcIndex(int index) => index >= 0 && index < Main.npc.Length && Main.npc[index] != null;

	static partial void PresentationUnit6(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		if (npc == null || c.Ints[0] < 156000 || c.Ints[0] > 156999) return;
		switch (c.Ints[0])
		{
			case Unit6CombatText:
			{
				// StrikeNPC_Inner 82241.
				bool crit = c.Ints[2] != 0;
				Color color;
				if (npc.friendly) color = crit ? CombatText.DamagedFriendlyCrit : CombatText.DamagedFriendly;
				else
				{
					color = crit ? CombatText.DamagedHostileCrit : CombatText.DamagedHostile;
					if (c.Ints[3] != 0) color = crit ? CombatText.OthersDamagedHostileCrit : CombatText.OthersDamagedHostile;
				}
				CombatText.NewText(new Rectangle((int)npc.position.X, (int)npc.position.Y, npc.width, npc.height), color, c.Ints[1], crit);
				handled = true;
				return;
			}
			case Unit6Gore346:
				HitFeed.Begin();
				try { Gore.NewGore(npc.position, npc.velocity, 517); } finally { HitFeed.End(); }
				handled = true;
				return;
			case Unit6HitSound:
				Unit6PlayHitSound(npc, c.Ints[1], c.Ints[2] != 0);
				handled = true;
				return;
			case Unit6SkeletronTaunt:
				ChatHelper.BroadcastChatMessage(NetworkText.FromKey("SkeletronText.Taunt1"), new Color(255, 0, 0));
				handled = true;
				return;
			case Unit6DeathSound:
			{
				// checkDead 79143.
				LegacySoundStyle legacySoundStyle = npc.DeathSound;
				if (npc.type == 229 && npc.IsShimmerVariant) legacySoundStyle = SoundID.NPCDeath6;
				if (legacySoundStyle != null) SoundEngine.PlaySound(legacySoundStyle, npc.position);
				handled = true;
				return;
			}
		}
	}

	// StrikeNPC_Inner 82478: selector = (int)ai[1] for type 1, else -1 (HitSound). The rare chicken draw was native.
	private static void Unit6PlayHitSound(NPC npc, int selector, bool rareChicken)
	{
		if (npc.type != 1)
		{
			if (npc.HitSound != null) SoundEngine.PlaySound(npc.HitSound, npc.position);
			return;
		}
		switch (selector)
		{
			case 5507: SoundEngine.PlaySound(SoundID.BalloonHurt, npc.position); break;
			case 5502: SoundEngine.PlaySound(SoundID.CatHurt, npc.position); break;
			case 5485: SoundEngine.PlaySound(rareChicken ? SoundID.ChickenHurtRare : SoundID.ChickenHurt, npc.position); break;
			case 5484: SoundEngine.PlaySound(SoundID.BellHurt, npc.position); break;
			case 5506: SoundEngine.PlaySound(SoundID.CrowHurt, npc.position); break;
			case 5503: SoundEngine.PlaySound(SoundID.DogHurt, npc.position); break;
			case 5534: SoundEngine.PlaySound(SoundID.FairyHurt, npc.position); break;
			case 5499: SoundEngine.PlaySound(SoundID.FrogHurt, npc.position); break;
			case 5500: SoundEngine.PlaySound(SoundID.GoatHurt, npc.position); break;
			case 5505: SoundEngine.PlaySound(SoundID.GoblinHurt, npc.position); break;
			case 5501: SoundEngine.PlaySound(SoundID.RetroHurt, npc.position); break;
			case 5504: SoundEngine.PlaySound(SoundID.TurkeyHurt, npc.position); break;
			case 5508: SoundEngine.PlaySound(SoundID.UndeadHurt, npc.position); break;
			case 5509: SoundEngine.PlaySound(SoundID.VampireHurt, npc.position); break;
			default: if (npc.HitSound != null) SoundEngine.PlaySound(npc.HitSound, npc.position); break;
		}
	}

	static partial void ServiceUnit6(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		if (npc == null || c.Ints[0] < 156000 || c.Ints[0] > 156999) return;
		int a1 = c.Ints[1], a2 = c.Ints[2];
		switch (c.Ints[0])
		{
			case Unit6Interaction:
				// StrikeNPC_Inner 82257: LocalPlayerInteraction(), then PlayerInteraction(owner) in single player.
				if (a1 == Main.myPlayer) npc.LocalPlayerInteraction();
				if (Main.netMode == 0 && a1 == Main.myPlayer) npc.PlayerInteraction(a1);
				InvalidateContext();
				handled = true;
				return;
			case Unit6WakeLocalAi0:
				// 82266 (types 438 / 379).
				if (!Unit6NpcIndex(a1)) return;
				if (Main.npc[a1].localAI[0] == 0f) Main.npc[a1].localAI[0] = 1f;
				handled = true;
				return;
			case Unit6TownPartner:
			{
				// 82274: the town NPC this one is talking to / sitting with.
				if (!Unit6NpcIndex(a1)) return;
				NPC nPC = Main.npc[a1];
				if (nPC.active)
				{
					nPC.ai[0] = 1f;
					nPC.ai[1] = 300 + Main.rand.Next(300);
					nPC.ai[2] = 0f;
					nPC.localAI[3] = 0f;
					nPC.direction = a2;
					nPC.netUpdate = true;
				}
				handled = true;
				return;
			}
			case Unit6Damage:
				// 82355: damage tracker, pending strike damage, and the shared life of a multi-part NPC.
				if (c.Ints[3] != 0) NPCDamageTracker.AddDamage(npc, a1, a2);
				if (npc.realLife >= 0)
				{
					if (!Unit6NpcIndex(npc.realLife)) return;
					NPC.AddStrikeDamage(Main.npc[npc.realLife], a2);
					Main.npc[npc.realLife].life -= a2;
					npc.life = Main.npc[npc.realLife].life;
					npc.lifeMax = Main.npc[npc.realLife].lifeMax;
				}
				else NPC.AddStrikeDamage(npc, a2);
				handled = true;
				return;
			case Unit6HitEffectAllWof:
				// 82464: a dying Wall of Flesh part shakes every part.
				for (int i = 0; i < Main.maxNPCs; i++)
				{
					if (Main.npc[i].active && (Main.npc[i].type == 113 || Main.npc[i].type == 114)) Main.npc[i].HitEffect(a1, a2);
				}
				InvalidateContext();
				handled = true;
				return;
			case Unit6CheckDeadOther:
				if (!Unit6NpcIndex(a1)) return;
				Main.npc[a1].checkDead();
				InvalidateContext();
				handled = true;
				return;
			case Unit6StrikePhaseChange:
				NPC.SetStrikePhaseChange(npc);
				handled = true;
				return;
			case Unit6LadyBugKilled:
				NPC.LadyBugKilled(new Vector2(c.Floats[0], c.Floats[1]), a1 != 0);
				handled = true;
				return;
			case Unit6MoonLordTrueEye:
				CallVoid(npc, "MoonLord_SpawnTrueEyeOfCthulhu");
				InvalidateContext();
				handled = true;
				return;
			case Unit6StingerExplosion:
				CallVoid(npc, "StingerExplosion");
				InvalidateContext();
				handled = true;
				return;
			case Unit6GoodWorldHands:
				Unit6GoodWorldSkeletronHands(npc);
				InvalidateContext();
				handled = true;
				return;
			case Unit6NoSpawnCycle:
				if (_noSpawnCycleField == null) _noSpawnCycleField = typeof(NPC).GetField("noSpawnCycle", BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public);
				if (_noSpawnCycleField == null) return;
				_noSpawnCycleField.SetValue(null, true);
				handled = true;
				return;
			case Unit6TownDeath:
				Unit6TownNpcDeath(npc);
				handled = true;
				return;
			case Unit6Clothier:
				// 79123 (the caller checked netMode, night and the type).
				if (!NPC.AnyNPCs(35))
				{
					for (int m = 0; m < 255; m++)
					{
						if (Main.player[m].active && !Main.player[m].dead && Main.player[m].killClothier)
						{
							NPC.SpawnSkeletron(m);
							break;
						}
					}
				}
				InvalidateContext();
				handled = true;
				return;
			case Unit6PrioritizedReset:
				if (WorldGen.prioritizedTownNPCType == npc.type) WorldGen.prioritizedTownNPCType = 0;
				handled = true;
				return;
			case Unit6EowLastSegment:
			{
				// DropEoWLoot 79378: no other active segment -> boss (the loot is CALL 29).
				bool last = true;
				for (int i = 0; i < Main.maxNPCs; i++)
				{
					if (i != npc.whoAmI && Main.npc[i].active && (Main.npc[i].type == 13 || Main.npc[i].type == 14 || Main.npc[i].type == 15))
					{
						last = false;
						break;
					}
				}
				SetBool(ref result, last);
				handled = true;
				return;
			}
			case Unit6DestroyerLootPosition:
			{
				// 79156: drop the loot at the segment closest to the target (Rust restores the position after the loot).
				if (npc.target < 0 || npc.target >= Main.player.Length || Main.player[npc.target] == null) return;
				Vector2 center = Main.player[npc.target].Center;
				float num7 = 100000000f;
				Vector2 vector2 = npc.position;
				for (int n = 0; n < Main.maxNPCs; n++)
				{
					if (Main.npc[n].active && (Main.npc[n].type == 134 || Main.npc[n].type == 135 || Main.npc[n].type == 136))
					{
						float num8 = Math.Abs(Main.npc[n].Center.X - center.X) + Math.Abs(Main.npc[n].Center.Y - center.Y);
						if (num8 < num7)
						{
							num7 = num8;
							vector2 = Main.npc[n].position;
						}
					}
				}
				npc.position = vector2;
				handled = true;
				return;
			}
			case Unit6DeathProgress:
				Unit6DeathProgressTail(npc);
				handled = true;
				return;
		}
	}

	// checkDead 79042 (getGoodWorld, type 36): three hand spawns on solid ground near the hand.
	private static void Unit6GoodWorldSkeletronHands(NPC npc)
	{
		int num2 = 3;
		for (int i = 0; i < num2; i++)
		{
			int num3 = 1000;
			for (int j = 0; j < num3; j++)
			{
				int num4 = (int)(npc.Center.X / 16f) + Main.rand.Next(-50, 51);
				int k;
				for (k = (int)(npc.Center.Y / 16f) + Main.rand.Next(-50, 51); k < Main.maxTilesY - 200 && !WorldGen.SolidTile(num4, k); k++)
				{
				}
				k--;
				if (!WorldGen.SolidTile(num4, k))
				{
					int num5 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), num4 * 16 + 8, k * 16, 32);
					if (Main.netMode == 2 && num5 < Main.maxNPCs)
					{
						NetMessage.SendData(23, -1, -1, null, num5);
					}
					break;
				}
			}
		}
	}

	// checkDead 79073: NPCLuck, the death text, the tombstone and the broadcast (the caller checked townNPC and the type).
	private static void Unit6TownNpcDeath(NPC npc)
	{
		if (Main.netMode != 2) CallVoid(npc, "NPCLuck");
		bool flag = true;
		NetworkText fullNetName = npc.GetFullNetName();
		int num6 = 19;
		if (npc.type == 369 || npc.type == 663 || NPCID.Sets.IsTownPet[npc.type])
		{
			num6 = 36;
			flag = false;
		}
		NetworkText networkText = NetworkText.FromKey(Lang.misc[num6].Key, fullNetName);
		if (flag)
		{
			for (int l = 0; l < 255; l++)
			{
				Player player = Main.player[l];
				if (player != null && player.active && player.difficulty != 2)
				{
					flag = false;
					break;
				}
			}
		}
		if (flag) npc.DropTombstoneTownNPC(networkText);
		ChatHelper.BroadcastChatMessage(networkText, ChatColors.Death);
	}

	// checkDead 79176: event progress and the invasion counter.
	private static void Unit6DeathProgressTail(NPC npc)
	{
		DD2Event.CheckProgress(npc.type);
		CallVoid(npc, "CheckProgressFrostMoon");
		CallVoid(npc, "CheckProgressPumpkinMoon");
		int nPCInvasionGroup = NPC.GetNPCInvasionGroup(npc.type);
		if (nPCInvasionGroup <= 0 || nPCInvasionGroup != Main.invasionType) return;
		int num9 = 1;
		switch (npc.type)
		{
			case 216: num9 = 5; break;
			case 395: num9 = 10; break;
			case 491: num9 = 10; break;
			case 471: num9 = 10; break;
			case 472: num9 = 0; break;
			case 387: num9 = 0; break;
		}
		if (num9 > 0)
		{
			Main.invasionSize -= num9;
			if (Main.invasionSize < 0) Main.invasionSize = 0;
			if (Main.netMode != 1) Main.ReportInvasionProgress(Main.invasionSizeStart - Main.invasionSize, Main.invasionSizeStart, nPCInvasionGroup + 3, 0);
			if (Main.netMode == 2) NetMessage.SendData(78, -1, -1, null, Main.invasionProgress, Main.invasionProgressMax, Main.invasionProgressIcon);
		}
	}
}
