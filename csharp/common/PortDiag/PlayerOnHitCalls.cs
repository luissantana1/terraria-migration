using Microsoft.Xna.Framework;
using Terraria;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.ID;

namespace Terraria.PortDiag;

// ABI 35 unit 42 (onhit_contact) CALLs 827..839 (plans/58, plans/player-abi35-brief.md). The native bodies are in
// rust/crates/terraria_rs/src/player/u42_onhit_contact.rs (OnHit, CollideWithNPCs, ApplyDamageToNPC, CanNPCBeHit). Each CALL
// runs one managed statement, or reads one NPC / projectile / victim value, on the real objects, in pristine order. Getters
// return in result->Ints / Floats; an Entity argument arrives as a handle (PushArgObject / ArgObjectAt).
internal static class OnHitCall
{
	internal const int VictimRead = 827, BossTrack = 828, Spawn = 829, SetLocalAi1 = 830, PushHandle = 831, NoTileCollide = 832,
		ImmuneMask = 833, NpcInfo = 834, HitSource = 835, Strike = 836, AddDps = 837, ProjectileInfo = 838, SetNpcImmune = 839;
}

internal static unsafe partial class PlayerBridge
{
	internal const int OnHitCallFirst = 827, OnHitCallLast = 839;

	private static bool ExecuteOnHitCall(Player p, int id, ref NativeNpcCommand c, NativePlayerHostResult* result)
	{
		int a1 = c.Ints[1], a2 = c.Ints[2], a3 = c.Ints[3];
		switch (id)
		{
			case OnHitCall.VictimRead:
			{
				// The victim of OnHit: an NPC or a player (other kinds are not an Entity victim of this entry).
				object v = ArgObjectAt(a1);
				if (v is NPC n)
				{
					result->Ints[0] = 0;
					result->Ints[1] = n.whoAmI;
					result->Ints[2] = n.type;
					result->Ints[3] = (n.SpawnedFromStatue ? 1 : 0) | (n.CanBeChasedBy(p) ? 2 : 0);
					Vector2 nc = n.Center;
					result->Floats[0] = nc.X; result->Floats[1] = nc.Y;
					result->Floats[2] = n.velocity.X; result->Floats[3] = n.velocity.Y;
					return true;
				}
				if (v is Player q)
				{
					result->Ints[0] = 1;
					result->Ints[1] = q.whoAmI;
					result->Ints[2] = 0;
					result->Ints[3] = 0;
					Vector2 qc = q.Center;
					result->Floats[0] = qc.X; result->Floats[1] = qc.Y;
					result->Floats[2] = q.velocity.X; result->Floats[3] = q.velocity.Y;
					return true;
				}
				result->Ints[0] = -1;
				return true;
			}
			case OnHitCall.BossTrack:
				// Main.BigBossProgressBar.TryTracking(victim.whoAmI) (pristine 6930).
				Main.BigBossProgressBar.TryTracking(a1);
				return true;
			case OnHitCall.Spawn:
			{
				// Projectile.NewProjectile with the source of the call: OnHit(victim, id), SetBonus(id) or InheritSource(projectile).
				IEntitySource src;
				switch (a1)
				{
					case 0: src = p.GetProjectileSource_OnHit(ArgObjectAt(a2) as Entity, a3); break;
					case 1: src = p.GetProjectileSource_SetBonus(a3); break;
					case 2: src = Projectile.InheritSource(a2 >= 0 && a2 < Main.projectile.Length ? Main.projectile[a2] : null); break;
					default: return false;
				}
				int index = Projectile.NewProjectile(src, c.Floats[0], c.Floats[1], c.Floats[2], c.Floats[3], c.Ints[4], c.Ints[5], c.Floats[4], c.Ints[6], c.Floats[5], c.Floats[6]);
				result->IntValue = index;
				InvalidateContext();
				return true;
			}
			case OnHitCall.SetLocalAi1:
				if (a1 < 0 || a1 >= Main.projectile.Length || Main.projectile[a1] == null) return false;
				Main.projectile[a1].localAI[1] = c.Floats[0];
				InvalidateContext();
				return true;
			case OnHitCall.PushHandle:
			{
				// The handle of an NPC (a1 = 0) or a player (a1 = 1) as an Entity argument of an entry.
				object o = null;
				if (a1 == 0) { if (a2 >= 0 && a2 < Main.maxNPCs) o = Main.npc[a2]; }
				else if (a2 >= 0 && a2 < Main.player.Length) o = Main.player[a2];
				result->IntValue = PushArgObject(o);
				return true;
			}
			case OnHitCall.NoTileCollide:
				if (a1 < 0 || a1 >= Main.maxNPCs || Main.npc[a1] == null) return false;
				result->IntValue = Main.npc[a1].noTileCollide ? 1 : 0;
				return true;
			case OnHitCall.ImmuneMask:
			{
				// bit i of Ints[i / 32]: Main.npc[i].immune[whoAmI] != 0 (seven words cover 224 NPCs).
				if (Main.maxNPCs > 224) return false;
				for (int k = 0; k < 8; k++) result->Ints[k] = 0;
				for (int i = 0; i < Main.maxNPCs; i++)
				{
					NPC n = Main.npc[i];
					if (n != null && n.immune[p.whoAmI] != 0) result->Ints[i >> 5] |= 1 << (i & 31);
				}
				return true;
			}
			case OnHitCall.NpcInfo:
			{
				// defense, the armor flags, the banner type and its DamageDealt sample, and the Center.
				if (a1 < 0 || a1 >= Main.maxNPCs || Main.npc[a1] == null) return false;
				NPC n = Main.npc[a1];
				result->Ints[0] = n.defense;
				result->Ints[1] = (n.ichor ? 1 : 0) | (n.brokenArmor ? 2 : 0) | (n.betsysCurse ? 4 : 0);
				int banner = BannerSystem.NPCtoBanner(n.BannerID());
				result->Ints[2] = banner;
				float sample = 0f;
				if (banner > 0)
				{
					sample = ItemID.Sets.BannerStrength[BannerSystem.BannerToItem(banner)].DamageDealt.Sample(Main.Difficulty);
				}
				result->Floats[0] = sample;
				Vector2 center = n.Center;
				result->Floats[1] = center.X;
				result->Floats[2] = center.Y;
				return true;
			}
			case OnHitCall.HitSource:
				if (a1 < 0 || a1 >= Main.maxNPCs || Main.npc[a1] == null) return false;
				NPCDamageTracker.SetSourceForNextHit(Main.npc[a1], new PlayerNPCHitSource(a2, a3, ArgObjectAt(c.Ints[4]) as string));
				return true;
			case OnHitCall.Strike:
			{
				// npc.StrikeNPC(damage, knockBack, hitDirection, crit, fromNet: false, whoAmI) (pristine 20616).
				if (a1 < 0 || a1 >= Main.maxNPCs || Main.npc[a1] == null) return false;
				int dmg = Main.npc[a1].StrikeNPC(a2, c.Floats[0], a3, c.Ints[4] != 0, fromNet: false, c.Ints[5]);
				result->IntValue = dmg;
				NpcBridge.InvalidateContext(); InvalidateContext();
				return true;
			}
			case OnHitCall.AddDps:
				p.addDPS(a1);
				return true;
			case OnHitCall.ProjectileInfo:
			{
				if (a1 < 0 || a1 >= Main.projectile.Length || Main.projectile[a1] == null) return false;
				Projectile pr = Main.projectile[a1];
				result->Ints[0] = pr.trap ? 1 : 0;
				result->Ints[1] = pr.minion ? 1 : 0;
				result->Ints[2] = pr.sentry ? 1 : 0;
				result->Ints[3] = (ProjectileID.Sets.MinionShot[pr.type] || ProjectileID.Sets.SentryShot[pr.type]) ? 1 : 0;
				return true;
			}
			case OnHitCall.SetNpcImmune:
				if (a1 < 0 || a1 >= Main.maxNPCs || Main.npc[a1] == null) return false;
				Main.npc[a1].immune[p.whoAmI] = a2;
				NpcBridge.InvalidateContext(); InvalidateContext();
				return true;
			default:
				return false;
		}
	}
}
