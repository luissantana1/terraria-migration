using Microsoft.Xna.Framework;
using Terraria.ID;

namespace Terraria.PortDiag;

// ABI 32 unit 10 `grapple` (plans/58, plans/player-unit-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u10_grapple.rs. Presentation and service ids 210000..=210999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	static partial void PresentationUnit10(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 210100: // StickyMovement's honey dust: i1 positions (f0, f1), (f2, f3), (f4, f5)
			{
				int count = c.Ints[1];
				if (count < 1 || count > 3) return;
				for (int k = 0; k < count; k++)
				{
					int d = Dust.NewDust(new Vector2(c.Floats[k * 2], c.Floats[k * 2 + 1]), 4, 16, 153, 0f, 0f, 50);
					Main.dust[d].scale += (float)Main.rand.Next(0, 6) * 0.1f;
					Main.dust[d].velocity *= 0.1f;
					Main.dust[d].noGravity = true;
				}
				handled = true;
				return;
			}
			case 210101: // Collision.StickyTiles' cobweb dust
				Dust.NewDust(new Vector2(c.Ints[1] * 16, c.Ints[2] * 16), 16, 16, 30);
				handled = true;
				return;
			case 210102: // FindPulley's camera shift (local player)
				Main.cameraX = Main.cameraX + c.Floats[0] - c.Floats[1];
				handled = true;
				return;
		}
	}

	static partial void ServiceUnit10(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 210000: // ChangeDir(i1)
				p.ChangeDir(c.Ints[1]);
				handled = true;
				return;
			case 210001: // RemoveAllGrapplingHooks()
				p.RemoveAllGrapplingHooks();
				InvalidateContext();
				handled = true;
				return;
			case 210002: // Main.projectile[i1].rotation
			{
				int i = c.Ints[1];
				if (i < 0 || i >= Main.maxProjectiles || Main.projectile[i] == null) return;
				result->FloatValue = Main.projectile[i].rotation;
				handled = true;
				return;
			}
			// 210003 (the minecart hook) is native since ABI 42 unit 48 (u10 G_HOOK_*, CALL 861 ops 43 / 44).
			case 210004: // Teleport(new Vector2(f0, f1), i1)
				p.Teleport(new Vector2(c.Floats[0], c.Floats[1]), c.Ints[1]);
				handled = true;
				return;
		}
	}
}
