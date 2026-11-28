using Terraria.GameContent.Achievements;
using Terraria.ID;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// ABI 33 unit 19 `shoot_c` (plans/58, plans/player-itemcheck-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u19_shoot_c.rs. Presentation and service ids 219000..=219999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
//
//   219000 presentation  ItemCheck_Shoot tail achievements for projectile i1: aiStyle 99 -> HandleSpecialEvent(p, 7),
//                        aiStyle 160 && Main.IsItAHappyWindyDay -> HandleSpecialEvent(p, 17)
//   219100 service       Ints[0..7] = bit set of Main.npc[k].CanBeChasedBy(p), k < Main.maxNPCs (GetZenithTarget)
//   219101 service       kill every projectile with type == i1 && owner == p.whoAmI (pristine loop, 5451 / 5738)
//   219102 service       projectile i1: i2 bit 0 magic = true, bit 1 melee = true, bit 2 originalDamage = i3, bit 3 localAI[0] = f0
//   219103 service       BoolValue = no projectile of type i1 owned by p has ai[0] != 2 (killing card)
//   219104 service       killing card detonation: every projectile of type i1 owned by p stops, ai[0] = 2, netUpdate2,
//                        ResetLocalNPCHitImmunity(), Damage()
//   219105 service       kill every golf ball (ProjectileID.Sets.IsAGolfBall) owned by p
//   219106 service       GetEffectiveArmor(i1): Ints[0] = IsAir, Ints[1] = shoot
internal static unsafe partial class PlayerBridge
{
	private const int U19SpawnAchievements = 219000;
	private const int U19ChaseMask = 219100, U19KillOwnedOfType = 219101, U19SetProjectileFields = 219102, U19KillingCardAllStopped = 219103;
	private const int U19KillingCardDetonate = 219104, U19KillOwnedGolfBalls = 219105, U19EffectiveArmor = 219106;

	static partial void PresentationUnit19(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] != U19SpawnAchievements) return;
		int index = c.Ints[1];
		if (index < 0 || index >= Main.projectile.Length || Main.projectile[index] == null) return;
		Projectile j = Main.projectile[index];
		if (j.aiStyle == 99) AchievementsHelper.HandleSpecialEvent(p, 7);
		if (j.aiStyle == 160 && Main.IsItAHappyWindyDay) AchievementsHelper.HandleSpecialEvent(p, 17);
		handled = true;
	}

	static partial void ServiceUnit19(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case U19ChaseMask:
				for (int k = 0; k < Main.maxNPCs; k++)
				{
					if (Main.npc[k].CanBeChasedBy(p)) result->Ints[k >> 5] |= 1 << (k & 31);
				}
				handled = true;
				return;
			case U19KillOwnedOfType:
				for (int l = 0; l < 1000; l++)
				{
					Projectile j = Main.projectile[l];
					if (j.type == c.Ints[1] && j.owner == p.whoAmI) j.Kill();
				}
				InvalidateContext();
				handled = true;
				return;
			case U19SetProjectileFields:
			{
				int index = c.Ints[1], mask = c.Ints[2];
				if (index < 0 || index >= Main.projectile.Length || Main.projectile[index] == null) return;
				Projectile j = Main.projectile[index];
				if ((mask & 1) != 0) j.magic = true;
				if ((mask & 2) != 0) j.melee = true;
				if ((mask & 4) != 0) j.originalDamage = c.Ints[3];
				if ((mask & 8) != 0) j.localAI[0] = c.Floats[0];
				InvalidateContext();
				handled = true;
				return;
			}
			case U19KillingCardAllStopped:
			{
				bool flag = true;
				for (int l = 0; l < 1000; l++)
				{
					Projectile j = Main.projectile[l];
					if (j.type == c.Ints[1] && j.owner == p.whoAmI && j.ai[0] != 2f)
					{
						flag = false;
						break;
					}
				}
				SetBool(result, flag);
				handled = true;
				return;
			}
			case U19KillingCardDetonate:
				for (int l = 0; l < 1000; l++)
				{
					Projectile j = Main.projectile[l];
					if (j.type == c.Ints[1] && j.owner == p.whoAmI)
					{
						j.velocity = Vector2.Zero;
						j.ai[0] = 2f;
						j.netUpdate2 = true;
						j.ResetLocalNPCHitImmunity();
						j.Damage();
					}
				}
				InvalidateContext(); NpcBridge.InvalidateContext();
				handled = true;
				return;
			case U19KillOwnedGolfBalls:
				for (int l = 0; l < 1000; l++)
				{
					if (ProjectileID.Sets.IsAGolfBall[Main.projectile[l].type] && Main.projectile[l].owner == p.whoAmI) Main.projectile[l].Kill();
				}
				InvalidateContext();
				handled = true;
				return;
			case U19EffectiveArmor:
			{
				int slot = c.Ints[1];
				if (p.armor == null || slot < 0 || slot >= p.armor.Length) return;
				Item item = p.GetEffectiveArmor(slot);
				result->Ints[0] = item.IsAir ? 1 : 0;
				result->Ints[1] = item.shoot;
				handled = true;
				return;
			}
		}
	}
}
