using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.GameContent;
using Terraria.ID;

namespace Terraria.PortDiag;

// ABI 32 unit 6 `horizontal` (plans/58, plans/player-unit-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u6_horizontal.rs. Presentation and service ids 206000..=206999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	private const int P6SoundMountHop = 206000, P6TrackSparks = 206001, P6MowDust = 206002, P6MowGrassTileDust = 206003;
	private const int S6HeldUseTurn = 206500, S6ChangeDir = 206501, S6CollideWithNpcs = 206502, S6RotatedRelativePoint = 206503,
		S6TryDigging = 206504, S6CutTiles = 206505, S6MowGrassQuery = 206506, S6SetTileType = 206507;

	// Player's private ItemCheck_GetTileCutIgnoreList / ItemCheck_CutTiles (ABI 33 owns them), bound once by name.
	private static Func<Player, Item, bool[]> _u6CutIgnoreList;
	private static Action<Player, Item, Rectangle, bool[], bool> _u6CutTiles;

	static partial void PresentationUnit6(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case P6SoundMountHop:
				SoundEngine.PlaySound(SoundID.Item168, p.Center);
				handled = true;
				return;
			case P6TrackSparks:
				U6TrackSparks(p);
				handled = true;
				return;
			case P6MowDust:
			{
				// pristine MowTheLawn 20465-20472
				Dust dust = Dust.NewDustDirect(new Vector2(c.Floats[0], c.Floats[1]), 0, 0, 31, 0f, (0f - p.gravDir) * 0.25f, 127);
				dust.scale = 0.9f;
				dust.position -= new Vector2(4f);
				if (dust.velocity.Y > 0f)
				{
					dust.velocity.Y *= -1f;
				}
				dust.velocity *= 0.25f;
				handled = true;
				return;
			}
			case P6MowGrassTileDust:
			{
				// pristine MowGrassTile 20520-20524 (before the type changes)
				int x = c.Ints[1], y = c.Ints[2];
				if (x < 0 || y < 0 || x >= Main.maxTilesX || y >= Main.maxTilesY) return;
				Tile tile = Main.tile[x, y];
				if (tile == null) return;
				int num2 = WorldGen.KillTile_GetTileDustAmount(fail: true, tile);
				for (int i = 0; i < num2; i++)
				{
					WorldGen.KillTile_MakeTileDust(x, y, tile);
				}
				handled = true;
				return;
			}
		}
	}

	/// The track-rider block of HorizontalMovement (pristine 19986-20023; the right-hand copy 20043-20080 is identical).
	private static void U6TrackSparks(Player p)
	{
		SoundEngine.PlaySound(SoundID.Item55, (int)p.position.X + p.width / 2, (int)p.position.Y + p.height / 2);
		DelegateMethods.Minecart.rotation = p.fullRotation;
		DelegateMethods.Minecart.rotationOrigin = p.fullRotationOrigin;
		if ((double)Math.Abs(p.velocity.X) > (double)p.maxRunSpeed * 0.66)
		{
			if (Main.rand.Next(2) == 0)
			{
				Minecart.WheelSparks(p.mount.Delegations.MinecartDust, p.position + p.velocity * 0.66f, p.width, p.height, 1, p.MinecartSettings);
			}
			if (Main.rand.Next(2) == 0)
			{
				Minecart.WheelSparks(p.mount.Delegations.MinecartDust, p.position + p.velocity * 0.33f, p.width, p.height, 1, p.MinecartSettings);
			}
			if (Main.rand.Next(2) == 0)
			{
				Minecart.WheelSparks(p.mount.Delegations.MinecartDust, p.position, p.width, p.height, 1, p.MinecartSettings);
			}
		}
		else if ((double)Math.Abs(p.velocity.X) > (double)p.maxRunSpeed * 0.33)
		{
			if (Main.rand.Next(3) != 0)
			{
				Minecart.WheelSparks(p.mount.Delegations.MinecartDust, p.position + p.velocity * 0.5f, p.width, p.height, 1, p.MinecartSettings);
			}
			if (Main.rand.Next(3) != 0)
			{
				Minecart.WheelSparks(p.mount.Delegations.MinecartDust, p.position, p.width, p.height, 1, p.MinecartSettings);
			}
		}
		else
		{
			Minecart.WheelSparks(p.mount.Delegations.MinecartDust, p.position, p.width, p.height, 1, p.MinecartSettings);
		}
	}

	static partial void ServiceUnit6(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case S6HeldUseTurn:
			{
				bool useTurn = p.inventory[p.selectedItem].useTurn;
				result->BoolValue = (byte)(useTurn ? 1 : 0);
				result->IntValue = useTurn ? 1 : 0;
				handled = true;
				return;
			}
			case S6ChangeDir:
				p.ChangeDir(c.Ints[1]);
				handled = true;
				return;
			case S6CollideWithNpcs:
				result->IntValue = p.CollideWithNPCs(new Rectangle(c.Ints[1], c.Ints[2], c.Ints[3], c.Ints[4]), c.Floats[0], c.Floats[1], c.Ints[5], c.Ints[6], c.Ints[7]);
				InvalidateContext(); NpcBridge.InvalidateContext();
				handled = true;
				return;
			case S6RotatedRelativePoint:
			{
				Vector2 v = p.RotatedRelativePoint(new Vector2(c.Floats[0], c.Floats[1]));
				result->Floats[0] = v.X;
				result->Floats[1] = v.Y;
				handled = true;
				return;
			}
			case S6TryDigging:
				MinecartDiggerHelper.Instance.TryDigging(p, new Vector2(c.Floats[0], c.Floats[1]), c.Ints[1], c.Ints[2]);
				handled = true;
				return;
			case S6CutTiles:
			{
				if (_u6CutIgnoreList == null || _u6CutTiles == null)
				{
					const BindingFlags flags = BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public;
					MethodInfo ignore = typeof(Player).GetMethod("ItemCheck_GetTileCutIgnoreList", flags, null, new[] { typeof(Item) }, null);
					MethodInfo cut = typeof(Player).GetMethod("ItemCheck_CutTiles", flags, null, new[] { typeof(Item), typeof(Rectangle), typeof(bool[]), typeof(bool) }, null);
					if (ignore == null || cut == null) return;
					_u6CutIgnoreList = (Func<Player, Item, bool[]>)Delegate.CreateDelegate(typeof(Func<Player, Item, bool[]>), ignore);
					_u6CutTiles = (Action<Player, Item, Rectangle, bool[], bool>)Delegate.CreateDelegate(typeof(Action<Player, Item, Rectangle, bool[], bool>), cut);
				}
				Item held = p.HeldItem;
				bool[] shouldIgnore = _u6CutIgnoreList(p, held);
				_u6CutTiles(p, held, new Rectangle(c.Ints[1], c.Ints[2], c.Ints[3], c.Ints[4]), shouldIgnore, true);
				InvalidateContext(); NpcBridge.InvalidateContext();
				handled = true;
				return;
			}
			case S6MowGrassQuery:
			{
				int x = c.Ints[1], y = c.Ints[2];
				int type = -1;
				if (x >= 0 && y >= 0 && x < Main.maxTilesX && y < Main.maxTilesY)
				{
					Tile tile = Main.tile[x, y];
					if (tile != null && WorldGen.CanKillTile(x, y, WorldGen.SpecialKillTileContext.MowingTheGrass))
					{
						type = tile.type;
					}
				}
				result->IntValue = type;
				handled = true;
				return;
			}
			case S6SetTileType:
			{
				int x = c.Ints[1], y = c.Ints[2];
				if (x < 0 || y < 0 || x >= Main.maxTilesX || y >= Main.maxTilesY) return;
				Tile tile = Main.tile[x, y];
				if (tile == null) return;
				tile.type = (ushort)c.Ints[3];
				handled = true;
				return;
			}
		}
	}
}
