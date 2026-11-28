using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.Drawing;
using Terraria.ID;
using Terraria.Testing;

namespace Terraria.PortDiag;

// ABI 33 unit 16 `melee` (plans/58, plans/player-itemcheck-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u16_melee.rs. Presentation and service ids 216000..=216999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
//
//   216000 presentation  ParticleOrchestrator.RequestParticleSpawn(false, kind of item i1, Main.npc[i2].Center, whoAmI):
//                        3258 SlapHand, 5382 WaffleIron, 3351 ClassyCane, 5129 FlyMeal (+ progression event 42 for a townNPC)
//   216100 service       NPC facts of Main.npc[i1]: IntValue = bits (1 active, 2 dontTakeDamage, 4 friendly, 8 townNPC,
//                        16 isLikeATownNPC, 32 noTileCollide, 64 immortal, 128 ZappingJellyfish, 256 HittableForOnHitRewards,
//                        512 CanBeChasedBy(p), 1024 IsLavaBait[catchItem], 2048 DebugOptions.LetProjectilesAimAtTargetDummies);
//                        Ints = type, life, lifeMax, width, height, catchItem, damage, immune[whoAmI]; Floats = position,
//                        velocity, value, ai[2]
//   216101 service       Ints[0..7] = NPCs with active && immune[whoAmI] == 0 (bit set)
//   216102 service       Ints[0..8] = players with active && hostile && !immune && !dead (bit set)
//   216103 service       Main.player[i1]: Floats[0..2] velocity, Floats[2..4] Center
//   216104 service       Main.npc[i1].position += netOffset (i2 = 1) / -= netOffset (i2 = -1)
//   216105 service       GetBannerBuffEffect(Main.npc[i1], out e): BoolValue, FloatValue = e.DamageDealt.Sample(Main.Difficulty)
//   216106 service       IntValue = Main.npc[i1].KeyBrandStrike(whoAmI, i2, (f0, f1))
//   216107 service       Projectile.TryMakingSnappingStoneStrike(GetProjectileSource_Item(item(i3)), p, whoAmI, Main.npc[i1], ref i2, 1): IntValue
//   216108 service       Item.RequestNewItem: i1 = 0 Misc(LuckyCoin) at (f2, f3), GrabDelayForAllPlayers; i1 = 1 OnHit(npc i4,
//                        LuckyCoin) at its Center, ReserveForLocalPlayer; type i2, stack i3, velocity (f0, f1)
//   216109 service       OnHit(v.Center.X, v.Center.Y, v): v = Main.npc[i2] (i1 = 0) / Main.player[i2] (i1 = 1)
//   216110 service       IntValue = Main.npc[i1].checkArmorPenetration(i2, f0)
//   216111 service       kill attempt (kept per pump depth), NPCDamageTracker source FromItem(i5), IntValue =
//                        Main.npc[i1].StrikeNPC(i2, f0, i3, i4 != 0, false, whoAmI)
//   216112 service       IntValue = BannerSystem.NPCtoBanner(Main.npc[i1].BannerID())
//   216113 service       the kill attempt of 216111: if DidNPCDie() OnKillNPC(ref attempt, item(i1)); BoolValue = died
//   216114 service       TagEffectStack.TryApplyTagToNPC(i1, Main.npc[i2])
//   216115 service       Main.projectile[i2]: i1 = 0 melee = true; i1 = 1 / 2 StatusNPC(i3) + Projectile.KillOldestJavelin(i2, i4,
//                        i3, Player._tentacleSpikesMax5 / _bloodButchererMax5)
//   216116 service       BoolValue = Player.SceneMetrics.NPCBannerBuff[i1]
//   216117 service       Hurt(PlayerDeathReason.ByNPC(i1), i2, i3, i4 pvp, i5 quiet, i6 crit, i7 cooldownCounter): the double
//                        in Ints[0..2] and FloatValue
//   216118 service       NPC.CatchNPC(i1)
//   216119 service       Ints[0..7] = NPCs with active && catchItem > 0 (bit set)
//   216120 service       BoolValue = Main.dedServ
//   216121 service       NetMessage.SendPlayerHurt(i1, PlayerDeathReason.ByPlayer(whoAmI), i2, i3, i4 crit, pvp: true, General)
internal static unsafe partial class PlayerBridge
{
	private const int U16Particle = 216000;
	private const int U16NpcFacts = 216100, U16MeleeCandidates = 216101, U16PvpCandidates = 216102, U16PlayerMotion = 216103,
		U16NetOffset = 216104, U16BannerEffect = 216105, U16KeyBrand = 216106, U16SnappingStone = 216107, U16RequestItem = 216108,
		U16OnHit = 216109, U16ArmorPenetration = 216110, U16Strike = 216111, U16NpcBanner = 216112, U16KillCheck = 216113,
		U16Tag = 216114, U16ProjectileOp = 216115, U16NpcBannerBuff = 216116, U16HurtByNpc = 216117, U16CatchNpc = 216118,
		U16CritterCandidates = 216119, U16DedServ = 216120, U16SendPlayerHurt = 216121;

	private static readonly NPCKillAttempt[] _u16Attempts = new NPCKillAttempt[64];
	private static readonly bool[] _u16AttemptSet = new bool[64];
	private static FieldInfo _u16TentacleSpikes, _u16BloodButcherer;

	private static NPC U16Npc(int i) => i >= 0 && i < Main.maxNPCs ? Main.npc[i] : null;

	static partial void PresentationUnit16(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != U16Particle) return;
		NPC n = U16Npc(c.Ints[2]);
		if (n == null) return;
		ParticleOrchestraType type;
		switch (c.Ints[1])
		{
			case 3258: type = ParticleOrchestraType.SlapHand; break;
			case 5382: type = ParticleOrchestraType.WaffleIron; break;
			case 3351: type = ParticleOrchestraType.ClassyCane; break;
			case 5129: type = ParticleOrchestraType.FlyMeal; break;
			default: return;
		}
		ParticleOrchestrator.RequestParticleSpawn(clientOnly: false, type, new ParticleOrchestraSettings { PositionInWorld = n.Center }, p.whoAmI);
		if (c.Ints[1] == 5129 && n.townNPC) AchievementsHelper.NotifyProgressionEvent(42);
		handled = true;
	}

	static partial void ServiceUnit16(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 216100 || id > 216121) return;
		int a1 = c.Ints[1], a2 = c.Ints[2], a3 = c.Ints[3];
		int depth = _depth - 1;
		switch (id)
		{
			case U16NpcFacts:
			{
				NPC n = U16Npc(a1);
				if (n == null) return;
				int bits = 0;
				if (n.active) bits |= 1;
				if (n.dontTakeDamage) bits |= 2;
				if (n.friendly) bits |= 4;
				if (n.townNPC) bits |= 8;
				if (n.isLikeATownNPC) bits |= 16;
				if (n.noTileCollide) bits |= 32;
				if (n.immortal) bits |= 64;
				if (n.type >= 0 && n.type < NPCID.Sets.ZappingJellyfish.Length && NPCID.Sets.ZappingJellyfish[n.type]) bits |= 128;
				if (n.HittableForOnHitRewards()) bits |= 256;
				if (n.CanBeChasedBy(p)) bits |= 512;
				int catchItem = n.catchItem;
				if (catchItem >= 0 && catchItem < ItemID.Sets.IsLavaBait.Length && ItemID.Sets.IsLavaBait[catchItem]) bits |= 1024;
				if (DebugOptions.LetProjectilesAimAtTargetDummies) bits |= 2048;
				result->IntValue = bits;
				result->Ints[0] = n.type; result->Ints[1] = n.life; result->Ints[2] = n.lifeMax; result->Ints[3] = n.width;
				result->Ints[4] = n.height; result->Ints[5] = catchItem; result->Ints[6] = n.damage;
				result->Ints[7] = p.whoAmI >= 0 && p.whoAmI < n.immune.Length ? n.immune[p.whoAmI] : 0;
				result->Floats[0] = n.position.X; result->Floats[1] = n.position.Y; result->Floats[2] = n.velocity.X; result->Floats[3] = n.velocity.Y;
				result->Floats[4] = n.value; result->Floats[5] = n.ai[2];
				break;
			}
			case U16MeleeCandidates:
			case U16CritterCandidates:
				for (int i = 0; i < Main.maxNPCs; i++)
				{
					NPC n = Main.npc[i];
					if (n == null || !n.active) continue;
					bool candidate = id == U16MeleeCandidates ? p.whoAmI >= 0 && p.whoAmI < n.immune.Length && n.immune[p.whoAmI] == 0 : n.catchItem > 0;
					if (candidate) result->Ints[i >> 5] |= 1 << (i & 31);
				}
				break;
			case U16PvpCandidates:
				for (int i = 0; i < Main.maxPlayers && i < 256; i++)
				{
					Player q = Main.player[i];
					if (q != null && q.active && q.hostile && !q.immune && !q.dead) result->Ints[i >> 5] |= 1 << (i & 31);
				}
				break;
			case U16PlayerMotion:
			{
				if (a1 < 0 || a1 >= Main.maxPlayers || Main.player[a1] == null) return;
				Player q = Main.player[a1];
				result->Floats[0] = q.velocity.X; result->Floats[1] = q.velocity.Y; result->Floats[2] = q.Center.X; result->Floats[3] = q.Center.Y;
				break;
			}
			case U16NetOffset:
			{
				NPC n = U16Npc(a1);
				if (n == null) return;
				if (a2 > 0) n.position += n.netOffset; else n.position -= n.netOffset;
				break;
			}
			case U16BannerEffect:
			{
				NPC n = U16Npc(a1);
				if (n == null) return;
				bool has = p.GetBannerBuffEffect(n, out ItemID.BannerEffect effect);
				SetBool(result, has);
				result->FloatValue = has ? effect.DamageDealt.Sample(Main.Difficulty) : 0f;
				break;
			}
			case U16KeyBrand:
			{
				NPC n = U16Npc(a1);
				if (n == null) return;
				result->IntValue = n.KeyBrandStrike(p.whoAmI, a2, new Vector2(c.Floats[0], c.Floats[1]));
				break;
			}
			case U16SnappingStone:
			{
				NPC n = U16Npc(a1);
				Item item = ItemAtRow(p, a3, depth);
				if (n == null || item == null) return;
				int dmg = a2;
				Projectile.TryMakingSnappingStoneStrike(p.GetProjectileSource_Item(item), p, p.whoAmI, n, ref dmg, 1);
				result->IntValue = dmg;
				break;
			}
			case U16RequestItem:
			{
				Vector2 velocity = new Vector2(c.Floats[0], c.Floats[1]);
				if (a1 == 0)
				{
					Item.RequestNewItem(p.GetItemSource_Misc(ItemSourceID.LuckyCoin), new Vector2(c.Floats[2], c.Floats[3]), a2, a3, 0, NewItemOwnership.GrabDelayForAllPlayers, velocity);
				}
				else
				{
					NPC n = U16Npc(c.Ints[4]);
					if (n == null) return;
					Item.RequestNewItem(velocity: velocity, source: p.GetItemSource_OnHit(n, ItemSourceID.LuckyCoin), center: n.Center, type: a2, stack: a3, prefix: 0, ownership: NewItemOwnership.ReserveForLocalPlayer);
				}
				break;
			}
			case U16OnHit:
			{
				Entity victim = a1 == 0 ? U16Npc(a2) : a2 >= 0 && a2 < Main.maxPlayers ? Main.player[a2] : null;
				if (victim == null) return;
				p.OnHit(victim.Center.X, victim.Center.Y, victim);
				break;
			}
			case U16ArmorPenetration:
			{
				NPC n = U16Npc(a1);
				if (n == null) return;
				result->IntValue = n.checkArmorPenetration(a2, c.Floats[0]);
				break;
			}
			case U16Strike:
			{
				NPC n = U16Npc(a1);
				if (n == null || depth < 0 || depth >= _u16Attempts.Length) return;
				_u16Attempts[depth] = new NPCKillAttempt(n);
				_u16AttemptSet[depth] = true;
				NPCDamageTracker.SetSourceForNextHit(n, PlayerNPCHitSource.FromItem(c.Ints[5]));
				result->IntValue = n.StrikeNPC(a2, c.Floats[0], a3, c.Ints[4] != 0, fromNet: false, p.whoAmI);
				break;
			}
			case U16NpcBanner:
			{
				NPC n = U16Npc(a1);
				if (n == null) return;
				result->IntValue = BannerSystem.NPCtoBanner(n.BannerID());
				break;
			}
			case U16KillCheck:
			{
				Item item = ItemAtRow(p, a1, depth);
				if (item == null || depth < 0 || depth >= _u16Attempts.Length || !_u16AttemptSet[depth]) return;
				_u16AttemptSet[depth] = false;
				bool died = _u16Attempts[depth].DidNPCDie();
				if (died) p.OnKillNPC(ref _u16Attempts[depth], item);
				SetBool(result, died);
				break;
			}
			case U16Tag:
			{
				NPC n = U16Npc(a2);
				if (n == null) return;
				p.TagEffectStack.TryApplyTagToNPC(a1, n);
				break;
			}
			case U16ProjectileOp:
			{
				if (a2 < 0 || a2 >= Main.maxProjectiles || Main.projectile[a2] == null) return;
				if (a1 == 0) { Main.projectile[a2].melee = true; break; }
				if (a1 != 1 && a1 != 2) return;
				_u16TentacleSpikes ??= typeof(Player).GetField("_tentacleSpikesMax5", BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public);
				_u16BloodButcherer ??= typeof(Player).GetField("_bloodButchererMax5", BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public);
				Point[] buffer = (Point[])(a1 == 1 ? _u16TentacleSpikes : _u16BloodButcherer).GetValue(null);
				Main.projectile[a2].StatusNPC(a3);
				Projectile.KillOldestJavelin(a2, c.Ints[4], a3, buffer);
				break;
			}
			case U16NpcBannerBuff:
			{
				bool[] buffs = Player.SceneMetrics.NPCBannerBuff;
				if (a1 < 0 || a1 >= buffs.Length) return; // the managed body throws the same IndexOutOfRangeException
				SetBool(result, buffs[a1]);
				break;
			}
			case U16HurtByNpc:
			{
				double value = p.Hurt(PlayerDeathReason.ByNPC(a1), a2, a3, c.Ints[4] != 0, c.Ints[5] != 0, c.Ints[6] != 0, c.Ints[7]);
				long bits = BitConverter.DoubleToInt64Bits(value);
				result->Ints[0] = (int)(bits & 0xFFFFFFFF); result->Ints[1] = (int)(bits >> 32);
				result->FloatValue = (float)value;
				break;
			}
			case U16CatchNpc:
				if (U16Npc(a1) == null) return;
				NPC.CatchNPC(a1);
				break;
			case U16DedServ:
				SetBool(result, Main.dedServ);
				break;
			case U16SendPlayerHurt:
				NetMessage.SendPlayerHurt(a1, PlayerDeathReason.ByPlayer(p.whoAmI), a2, a3, c.Ints[4] != 0, pvp: true, ImmunityCooldownID.General);
				break;
			default:
				return;
		}
		// The services that change (or may change) another entity make the next pump repack the context tables.
		switch (id)
		{
			case U16NpcFacts: case U16MeleeCandidates: case U16PvpCandidates: case U16PlayerMotion: case U16BannerEffect:
			case U16ArmorPenetration: case U16NpcBanner: case U16NpcBannerBuff: case U16CritterCandidates: case U16DedServ: case U16SendPlayerHurt:
				break;
			default:
				InvalidateContext(); NpcBridge.InvalidateContext();
				break;
		}
		handled = true;
	}
}
