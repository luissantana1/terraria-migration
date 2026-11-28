using Microsoft.Xna.Framework;
using Terraria.ID;

namespace Terraria.PortDiag;

// ABI 33 unit 18 `shoot_b` (plans/58, plans/player-itemcheck-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u18_shoot_b.rs. Presentation and service ids 218000..=218999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit18(Player p, ref NativeNpcCommand c, ref bool handled)
	{
	}

	/// Main.projectile[i] (the array has Main.maxProjectiles + 1 slots: NewProjectile answers 1000 when full).
	private static Projectile Unit18Projectile(int i) => i >= 0 && i < Main.projectile.Length ? Main.projectile[i] : null;

	private static bool Unit18Set(bool[] set, int t, NativePlayerHostResult* result)
	{
		if (t < 0 || t >= set.Length) return false;
		SetBool(result, set[t]);
		return true;
	}

	static partial void ServiceUnit18(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 218000: // Main.projectile[i1].<field i2> = i3 / f0
			{
				Projectile j = Unit18Projectile(c.Ints[1]);
				if (j == null) return;
				int k = c.Ints[3];
				switch (c.Ints[2])
				{
					case 0: j.noDropItem = k != 0; break;
					case 1: j.originalDamage = k; break;
					case 2: if (k < 0 || k >= j.localAI.Length) return; j.localAI[k] = c.Floats[0]; break;
					case 3: if (k < 0 || k >= j.ai.Length) return; j.ai[k] = c.Floats[0]; break;
					case 4: j.magic = k != 0; break;
					case 5: j.netUpdate = k != 0; break;
					case 6: j.netUpdate2 = k != 0; break;
					case 7: j.velocity = new Vector2(c.Floats[0], j.velocity.Y); break;
					default: return;
				}
				InvalidateContext();
				handled = true;
				return;
			}
			case 218001: // Main.projectile[i1].Kill()
			{
				Projectile j = Unit18Projectile(c.Ints[1]);
				if (j == null) return;
				j.Kill();
				InvalidateContext(); NpcBridge.InvalidateContext();
				handled = true;
				return;
			}
			case 218002: // (float)Main.projectile[i1].key
			{
				Projectile j = Unit18Projectile(c.Ints[1]);
				if (j == null) return;
				result->FloatValue = j.key;
				result->IntValue = j.key;
				handled = true;
				return;
			}
			case 218003: // Main.projPet[i1]
				handled = Unit18Set(Main.projPet, c.Ints[1], result);
				return;
			case 218004: // ProjectileID.Sets.MinionTargetingFeature[i1]
				handled = Unit18Set(ProjectileID.Sets.MinionTargetingFeature, c.Ints[1], result);
				return;
			case 218005: // ProjectileID.Sets.TurretFeature[i1]
				handled = Unit18Set(ProjectileID.Sets.TurretFeature, c.Ints[1], result);
				return;
			case 218006: // Stardust Dragon, new (pristine Player.cs 49116-49121): i1..i4 = the segments, i5 = damage
			{
				Projectile a = Unit18Projectile(c.Ints[1]), b = Unit18Projectile(c.Ints[2]), m = Unit18Projectile(c.Ints[3]), d = Unit18Projectile(c.Ints[4]);
				if (a == null || b == null || m == null || d == null) return;
				int damage = c.Ints[5];
				b.localAI[1] = c.Ints[3];
				m.localAI[1] = c.Ints[4];
				a.originalDamage = damage;
				b.originalDamage = damage;
				m.originalDamage = damage;
				d.originalDamage = damage;
				InvalidateContext();
				handled = true;
				return;
			}
			case 218007: // Stardust Dragon, extended (49124-49136): i1 = num152, i2 = num153, i3 = num146, i4 = damage
			{
				Projectile s0 = Unit18Projectile(c.Ints[1]), s1 = Unit18Projectile(c.Ints[2]), tail = Unit18Projectile(c.Ints[3]);
				if (s0 == null || s1 == null || tail == null) return;
				int damage = c.Ints[4];
				s0.localAI[1] = c.Ints[2];
				s0.netUpdate = true;
				s0.ai[1] = 1f;
				s1.localAI[1] = c.Ints[3];
				s1.netUpdate = true;
				s1.ai[1] = 1f;
				tail.ai[0] = s1.key;
				tail.netUpdate = true;
				tail.ai[1] = 1f;
				s0.originalDamage = damage;
				s1.originalDamage = damage;
				tail.originalDamage = damage;
				InvalidateContext();
				handled = true;
				return;
			}
			case 218008: // digtoise release (49020-49021)
			{
				Projectile j = Unit18Projectile(c.Ints[1]);
				if (j == null) return;
				j.netUpdate2 = true;
				j.ai[1] = 0f;
				InvalidateContext();
				handled = true;
				return;
			}
			case 218009: // digtoise steer (49029-49048): i2 != 0 sets velocity.X = f0; then ai[0] = f1
			{
				Projectile j = Unit18Projectile(c.Ints[1]);
				if (j == null) return;
				if (c.Ints[2] != 0) j.velocity = new Vector2(c.Floats[0], j.velocity.Y);
				j.ai[0] = c.Floats[1];
				InvalidateContext();
				handled = true;
				return;
			}
		}
	}
}
