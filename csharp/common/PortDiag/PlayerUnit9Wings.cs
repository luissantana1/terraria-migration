using Microsoft.Xna.Framework;
using Terraria.Graphics.Shaders;

namespace Terraria.PortDiag;

// ABI 32 unit 9 `wings` (plans/58, plans/player-unit-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u9_wings.rs. Presentation and service ids 209000..=209999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	private const int Unit9PresentWallDust = 209000, Unit9ServiceHeldTileWand = 209001;

	static partial void PresentationUnit9(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit9PresentWallDust:
			{
				// Pristine Player.cs 21831-21848 (WallClimbMovement / WallslideMovement slide dust): f0/f1 = corner,
				// i1 = slideDir < 0, i2 = gravDir < 0, i3 = the wall-climb mount's half scale.
				int d = Dust.NewDust(new Vector2(c.Floats[0], c.Floats[1]), 8, 8, 31);
				if (c.Ints[1] != 0) Main.dust[d].position.X -= 10f;
				if (c.Ints[2] != 0) Main.dust[d].position.Y -= 12f;
				Main.dust[d].velocity *= 0.1f;
				Main.dust[d].scale *= 1.2f;
				Main.dust[d].noGravity = true;
				Main.dust[d].shader = GameShaders.Armor.GetSecondaryShader(p.cShoe, p);
				if (c.Ints[3] != 0) Main.dust[d].scale *= 0.5f;
				handled = true;
				break;
			}
		}
	}

	static partial void ServiceUnit9(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit9ServiceHeldTileWand:
				result->IntValue = p.HeldItem.tileWand;
				handled = true;
				break;
		}
	}
}
