using Microsoft.Xna.Framework;
using Terraria.ID;
using Terraria.WorldBuilding;

namespace Terraria.PortDiag;

// ABI 33 unit 17 `shoot_a` (plans/58, plans/player-itemcheck-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u17_shoot_a.rs. Presentation and service ids 217000..=217999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit17(Player p, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit17(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 217000:
			{
				// ProjectileID.Sets facts of projectile type i1 (ItemCheck_Shoot 47554, 47576, 48005) and Main.projFrames (48151).
				// Out of range stays unhandled: pristine indexes the sets and throws there, and so does the managed rerun.
				int t = c.Ints[1];
				if (t < 0 || t >= ProjectileID.Sets.IsAPhaseblade.Length || t >= ProjectileID.Sets.IsAGolfBall.Length || t >= ProjectileID.Sets.NoMeleeSpeedVelocityScaling.Length || t >= Main.projFrames.Length) break;
				int bits = 0;
				if (ProjectileID.Sets.NoMeleeSpeedVelocityScaling[t]) bits |= 1 << 0;
				if (ProjectileID.Sets.IsAPhaseblade[t]) bits |= 1 << 1;
				if (ProjectileID.Sets.IsAGolfBall[t]) bits |= 1 << 2;
				result->IntValue = bits;
				result->Ints[0] = bits;
				result->Ints[1] = Main.projFrames[t];
				handled = true;
				break;
			}
			case 217001:
			{
				// The owned-projectile loops of ItemCheck_Shoot: 47805 (i3 = 0: Kill types i1 / i2) and 48394 (i3 = 1: type i1,
				// ai[1] == 2 → timeLeft = 4, else Kill).
				int a = c.Ints[1], b = c.Ints[2], mode = c.Ints[3];
				for (int j = 0; j < 1000; j++)
				{
					Projectile projectile = Main.projectile[j];
					if (mode == 0)
					{
						if (projectile.active && projectile.owner == p.whoAmI && (projectile.type == a || projectile.type == b))
						{
							projectile.Kill();
						}
					}
					else if (projectile.active && projectile.owner == p.whoAmI && projectile.type == a)
					{
						if (projectile.ai[1] == 2f)
						{
							projectile.timeLeft = 4;
						}
						else
						{
							projectile.Kill();
						}
					}
				}
				InvalidateContext();
				handled = true;
				break;
			}
			case 217002:
			{
				// A field write on a projectile ItemCheck_Shoot just spawned: 0 noDropItem = true, 1 ai[0] = f0,
				// 2 localAI[0] = f0, localAI[1] = f1.
				int index = c.Ints[1];
				if (index < 0 || index >= Main.maxProjectiles || Main.projectile[index] == null) break;
				Projectile projectile = Main.projectile[index];
				switch (c.Ints[2])
				{
					case 0: projectile.noDropItem = true; break;
					case 1: projectile.ai[0] = c.Floats[0]; break;
					case 2: projectile.localAI[0] = c.Floats[0]; projectile.localAI[1] = c.Floats[1]; break;
					default: return;
				}
				InvalidateContext();
				handled = true;
				break;
			}
			case 217003:
				// Item 76's harp notes (47891).
				result->FloatValue = Main.Camera.SmallerScaledAxis;
				handled = true;
				break;
			case 217004:
			{
				// Item 4262 (48379-48391): the mystic snake spot below tile (i1, i2) and the climb over active tiles above it.
				int found = 0, x = 0, num58 = -1;
				if (WorldUtils.Find(new Point(c.Ints[1], c.Ints[2]), Searches.Chain(new Searches.Down(31), new Conditions.MysticSnake()), out var res))
				{
					found = 1;
					x = res.X;
					num58 = res.Y;
					while (Main.tile[res.X, num58 - 1].active())
					{
						num58--;
						if (Main.tile[res.X, num58 - 1] == null || num58 < 10 || res.Y - num58 > 7)
						{
							num58 = -1;
							break;
						}
					}
				}
				result->Ints[0] = found;
				result->Ints[1] = x;
				result->Ints[2] = num58;
				handled = true;
				break;
			}
		}
	}
}
