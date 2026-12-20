using System;
using Microsoft.Xna.Framework;
using Terraria.GameContent.Drawing;
using Terraria.ID;

namespace Terraria.PortDiag;

// ABI 33 unit 15 `styles` (plans/58, plans/player-itemcheck-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u15_styles.rs. Presentation and service ids 215000..=215999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
//
//   215000 presentation  flare gun dust (hold style 1, item 930): i1 dust type, (f0, f1) position (gfxOffY included)
//   215001 presentation  item 4049 dust (hold style 1): (f0, f1) position
//   215002 presentation  Gore.NewGore((f0, f1), (f2, f3), i1, 0.8f) (use style 5, item 4262)
//   215003 presentation  item 5065 dust / particles (use style 5): i1 itemAnimation, (f0, f1) vector4, (f2, f3) vector5
//   215004 presentation  item 4715 dust (use style 12): (f0, f1) vector10
//   215100 service       facts: i1 item type (-1 none). IntValue bits 1 Main.dedServ, 2 petting.isPetSmall, 4 Item.claw[type],
//                        8 Item.staff[type], 16 type outside those arrays; Ints[0..4] bodyFrame, Ints[4] mount.Frame
//   215101 service       HandPosition.HasValue ? HandPosition.Value : Center -> Floats[0], Floats[1]
//   215102 service       Main.tile[i1, i2] (created when null) is an active campfire with frameY < 54 -> BoolValue
//   215103 service       QuickSpawnItem(GetItemSource_Item(item row i1), 969)
//   215104 service       Main.mouseItem.stack--, TurnToAir() at 0
internal static unsafe partial class PlayerBridge
{
	private const int U15FlareDust = 215000, U15StealthDust = 215001, U15Gore = 215002, U15PrincessWeapon = 215003, U15Dust4715 = 215004;
	private const int U15Facts = 215100, U15HandPosition = 215101, U15CampfireAt = 215102, U15QuickSpawnMarshmallow = 215103, U15MouseItemUseOne = 215104;

	static partial void PresentationUnit15(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case U15FlareDust:
			{
				int num5 = c.Ints[1];
				int num6 = Dust.NewDust(new Vector2(c.Floats[0], c.Floats[1]), 6, 6, num5, 0f, 0f, 100, default(Color), 1.6f);
				Main.dust[num6].noGravity = true;
				Main.dust[num6].velocity.Y -= 4f * p.gravDir;
				if (num5 == 66)
				{
					Main.dust[num6].color = Main.hslToRgb(Main.GlobalTimeWrappedHourly * 0.6f % 1f, 1f, 0.5f);
					Main.dust[num6].scale *= 0.5f;
					Main.dust[num6].velocity *= 0.75f;
				}
				handled = true;
				return;
			}
			case U15StealthDust:
			{
				Dust dust = Dust.NewDustPerfect(new Vector2(c.Floats[0], c.Floats[1]), 31, Vector2.Zero, 127, default(Color), 0.7f);
				dust.noGravity = true;
				dust.velocity = Main.rand.NextVector2Circular(1f, 1f) + new Vector2(0f, -1f);
				handled = true;
				return;
			}
			case U15Gore:
				Gore.NewGore(new Vector2(c.Floats[0], c.Floats[1]), new Vector2(c.Floats[2], c.Floats[3]), c.Ints[1], 0.8f);
				handled = true;
				return;
			case U15PrincessWeapon:
			{
				int itemAnimation = c.Ints[1];
				Vector2 vector4 = new Vector2(c.Floats[0], c.Floats[1]);
				Vector2 vector5 = new Vector2(c.Floats[2], c.Floats[3]);
				if (itemAnimation % 2 == 0)
				{
					Color newColor = Main.hslToRgb(0.92f, 1f, 0.5f);
					int num23 = Dust.NewDust(vector4, 0, 0, 267, 0f, 0f, 0, newColor);
					Main.dust[num23].position = vector4 - p.velocity + Main.rand.NextVector2Circular(10f, 10f);
					Main.dust[num23].noGravity = true;
					Main.dust[num23].scale = 0.3f;
					Main.dust[num23].fadeIn = Main.rand.NextFloat() * 1.2f;
					Main.dust[num23].velocity = Main.rand.NextVector2Circular(1f, 1f) + p.velocity;
					if (num23 != 6000)
					{
						Dust dust = Dust.CloneDust(num23);
						dust.scale /= 2f;
						dust.fadeIn *= 0.85f;
						dust.color = new Color(255, 255, 255, 255);
					}
				}
				if (itemAnimation % 4 == 0)
				{
					ParticleOrchestrator.RequestParticleSpawn(clientOnly: true, ParticleOrchestraType.PrincessWeapon, new ParticleOrchestraSettings
					{
						PositionInWorld = vector4,
						MovementVector = vector5 * 0.1f + Main.rand.NextVector2Circular(2f, 2f) + p.velocity
					}, p.whoAmI);
				}
				handled = true;
				return;
			}
			case U15Dust4715:
			{
				Vector2 vector10 = new Vector2(c.Floats[0], c.Floats[1]);
				Dust dust2 = Dust.NewDustPerfect(vector10, 228, Main.rand.NextVector2CircularEdge(1f, 1f));
				dust2.noGravity = true;
				dust2.noLight = true;
				dust2.velocity *= 2f;
				float num37 = 0.5f;
				for (float num38 = 0f; num38 < 1f; num38 += 0.5f)
				{
					if (Main.rand.Next(3) == 0)
					{
						Dust dust3 = Dust.NewDustPerfect(vector10, 278, Vector2.UnitY.RotatedBy(num38 * (MathF.PI * 2f) + Main.rand.NextFloat() * num37 - num37 * 0.5f + MathF.PI / 2f) * (2f + Main.rand.NextFloat() * 1f), 150, Color.Lerp(Color.White, Color.HotPink, Main.rand.NextFloat() * 0.5f + 0.5f), 0.45f);
						dust3.noGravity = true;
						dust3.velocity *= 0.5f;
						dust3.customData = p;
						dust3.position += dust3.velocity * 6f;
					}
				}
				for (float num39 = 0f; num39 < 1f; num39 += 0.5f)
				{
					if (Main.rand.Next(3) == 0)
					{
						Dust dust4 = Dust.NewDustPerfect(vector10, 278, Vector2.UnitY.RotatedBy(num39 * (MathF.PI * 2f) + Main.rand.NextFloat() * num37 - num37 * 0.5f + MathF.PI / 2f) * (0.5f + Main.rand.NextFloat() * 1f), 150, Color.Lerp(Color.White, Color.Gold, Main.rand.NextFloat() * 0.5f + 0.5f), 0.45f);
						dust4.noGravity = true;
						dust4.velocity *= 0.5f;
						dust4.customData = p;
						dust4.position += dust4.velocity * 6f;
					}
				}
				handled = true;
				return;
			}
		}
	}

	static partial void ServiceUnit15(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case U15Facts:
			{
				int type = c.Ints[1];
				int flags = 0;
				// Plan 72, 10a.visual round 2: the linked host runs as the dedicated server, which returns early from the use and hold styles
				// (`if (Main.dedServ) return;`), so the local player's itemLocation, itemRotation and composite arms were never set (no
				// front arm over the sword, held items at stale positions, no melee hitbox). The linked local player is a single-player
				// player: its styles run as when not dedicated. Inert unlinked (LinkedLocal.Active is false there).
				if (Main.dedServ && !(Terraria.PortDiag.LinkedLocal.Active && p.whoAmI == SyntheticPlayer.Slot)) flags |= 1;
				if (p.petting.isPetSmall) flags |= 2;
				if (type >= 0)
				{
					if (type >= Item.claw.Length || type >= Item.staff.Length) flags |= 16;
					else
					{
						if (Item.claw[type]) flags |= 4;
						if (Item.staff[type]) flags |= 8;
					}
				}
				result->IntValue = flags;
				result->Ints[0] = p.bodyFrame.X;
				result->Ints[1] = p.bodyFrame.Y;
				result->Ints[2] = p.bodyFrame.Width;
				result->Ints[3] = p.bodyFrame.Height;
				result->Ints[4] = p.mount.Frame;
				handled = true;
				return;
			}
			case U15HandPosition:
			{
				// Pristine reads the property twice (HasValue, then Value).
				Vector2 v = p.HandPosition.HasValue ? p.HandPosition.Value : p.Center;
				result->Floats[0] = v.X;
				result->Floats[1] = v.Y;
				handled = true;
				return;
			}
			case U15CampfireAt:
			{
				int x = c.Ints[1], y = c.Ints[2];
				if (x < 0 || y < 0 || x >= Main.tile.GetLength(0) || y >= Main.tile.GetLength(1)) return; // pristine throws: run managed
				if (Main.tile[x, y] == null) Main.tile[x, y] = new Tile();
				Tile tile = Main.tile[x, y];
				bool campfire = tile.active() && TileID.Sets.Campfires[tile.type] && tile.frameY < 54;
				result->BoolValue = B(campfire);
				result->IntValue = campfire ? 1 : 0;
				handled = true;
				return;
			}
			case U15QuickSpawnMarshmallow:
			{
				Item item = ItemAtRow(p, c.Ints[1], _depth - 1);
				if (item == null) return;
				p.QuickSpawnItem(p.GetItemSource_Item(item), 969);
				handled = true;
				return;
			}
			case U15MouseItemUseOne:
				Main.mouseItem.stack--;
				if (Main.mouseItem.stack == 0) Main.mouseItem.TurnToAir();
				handled = true;
				return;
		}
	}
}
