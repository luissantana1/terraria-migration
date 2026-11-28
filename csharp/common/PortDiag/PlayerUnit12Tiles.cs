using System.Collections.Generic;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.GameContent.Achievements;

namespace Terraria.PortDiag;

// ABI 32 unit 12 `tiles` (plans/58, plans/player-unit-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u12_tiles.rs. Presentation and service ids 212000..=212999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
//
//   212000 presentation  MakeFloorDust(i1 Falling, i2 type, i3 frameX, i4 frameY, i5 paintColor) (private: reflection)
//   212001 presentation  BordersMovement effects: i1 bit 0 Main.cameraX = 0, bit 1 Main.cameraY = 0; i2 >= 0
//                        AchievementsHelper.NotifyProgressionEvent(i2); i3 / i4 >= 0 AchievementsHelper.HandleSpecialEvent(p, i3 / i4)
//   212100 service       read TouchedTiles: IntValue = Count, Ints[0..8] = up to 4 points (x, y) from index i1
//   212101 service       write TouchedTiles: i1 = 0 new list / 1 append, i2 = points (0..=4) in Floats[0..8]; i3 = 1 last
//                        chunk: apply the Collision statics (i4 = mask, i5 = values)
//   212102 service       set the Collision statics: i1 = mask, i2 = values
//   212103 service       BoolValue = Main.skyblockWorld
//   212104 service       Wiring.HitSwitch(i1, i2)
// Collision statics bits: 1 up, 2 down, 4 stair, 8 stairFall, 16 sloping.
internal static unsafe partial class PlayerBridge
{
	private const int U12MakeFloorDust = 212000, U12BordersEffects = 212001;
	private const int U12TouchedRead = 212100, U12TouchedWrite = 212101, U12CollisionStatics = 212102, U12Skyblock = 212103, U12HitSwitch = 212104;
	private static MethodInfo _u12MakeFloorDust;

	static partial void PresentationUnit12(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case U12MakeFloorDust:
				_u12MakeFloorDust ??= typeof(Player).GetMethod("MakeFloorDust", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
				_u12MakeFloorDust.Invoke(p, new object[] { c.Ints[1] != 0, c.Ints[2], c.Ints[3], c.Ints[4], c.Ints[5] });
				handled = true;
				return;
			case U12BordersEffects:
				if ((c.Ints[1] & 1) != 0) Main.cameraX = 0f;
				if ((c.Ints[1] & 2) != 0) Main.cameraY = 0f;
				if (c.Ints[2] >= 0) AchievementsHelper.NotifyProgressionEvent(c.Ints[2]);
				if (c.Ints[3] >= 0) AchievementsHelper.HandleSpecialEvent(p, c.Ints[3]);
				if (c.Ints[4] >= 0) AchievementsHelper.HandleSpecialEvent(p, c.Ints[4]);
				handled = true;
				return;
		}
	}

	static partial void ServiceUnit12(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case U12TouchedRead:
			{
				List<Point> list = p.TouchedTiles;
				int count = list?.Count ?? 0, start = c.Ints[1];
				result->IntValue = count;
				for (int k = 0; k < 4 && start + k < count; k++)
				{
					if (start + k < 0) return; // unhandled: a bad index is a native failure
					result->Ints[2 * k] = list[start + k].X;
					result->Ints[2 * k + 1] = list[start + k].Y;
				}
				handled = true;
				return;
			}
			case U12TouchedWrite:
			{
				int n = c.Ints[2];
				if (n < 0 || n > 4) return;
				if (c.Ints[1] == 0 || p.TouchedTiles == null)
				{
					p.TouchedTiles?.Clear();
					p.TouchedTiles = new List<Point>();
				}
				for (int k = 0; k < n; k++) p.TouchedTiles.Add(new Point((int)c.Floats[2 * k], (int)c.Floats[2 * k + 1]));
				if (c.Ints[3] != 0) U12ApplyCollisionStatics(c.Ints[4], c.Ints[5]);
				handled = true;
				return;
			}
			case U12CollisionStatics:
				U12ApplyCollisionStatics(c.Ints[1], c.Ints[2]);
				handled = true;
				return;
			case U12Skyblock:
				result->BoolValue = (byte)(Main.skyblockWorld ? 1 : 0);
				result->IntValue = Main.skyblockWorld ? 1 : 0;
				handled = true;
				return;
			case U12HitSwitch:
				Wiring.HitSwitch(c.Ints[1], c.Ints[2]);
				InvalidateContext(); NpcBridge.InvalidateContext();
				handled = true;
				return;
		}
	}

	private static void U12ApplyCollisionStatics(int mask, int bits)
	{
		if ((mask & 1) != 0) Collision.up = (bits & 1) != 0;
		if ((mask & 2) != 0) Collision.down = (bits & 2) != 0;
		if ((mask & 4) != 0) Collision.stair = (bits & 4) != 0;
		if ((mask & 8) != 0) Collision.stairFall = (bits & 8) != 0;
		if ((mask & 16) != 0) Collision.sloping = (bits & 16) != 0;
	}
}
