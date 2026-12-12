using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.GameContent;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.Events;
using Terraria.ID;

namespace Terraria.PortDiag;

// ABI 32 unit 1 `body_a` (plans/58, plans/player-unit-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u1_body_a.rs. Presentation and service ids 201000..=201999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	// Plan 70, 8c1 part 11: set by case 201011 when the lookup ran to its end; read by case 201013 (the vanilla order: interact only after a lookup that did not throw).
	private static bool _smartLookupDone;
	private static MethodInfo _unit1SpectateNext;

	static partial void PresentationUnit1(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 201500: // mount type 0 lights (pristine 24663-24669)
			{
				int num = c.Ints[1], j = c.Ints[2], direction = c.Ints[3];
				Lighting.AddLight(num, j, 0.5f, 0.2f, 0.05f);
				Lighting.AddLight(num + direction, j, 0.5f, 0.2f, 0.05f);
				Lighting.AddLight(num + direction * 2, j, 0.5f, 0.2f, 0.05f);
				handled = true;
				break;
			}
			case 201501: // accSnappingStoneLightUp lights at Center (24763-24777)
			{
				Vector2 center = new Vector2(c.Floats[0], c.Floats[1]);
				int bits = c.Ints[1];
				if ((bits & 1) != 0) Lighting.AddLight(center, 0.1f, 0.25f, 0.4f);
				if ((bits & 2) != 0) Lighting.AddLight(center, 0.4f, 0.25f, 0.1f);
				if ((bits & 4) != 0) Lighting.AddLight(center, 0.2f, 0.25f, 0.6f);
				handled = true;
				break;
			}
			case 201502: // one mana-heat dust pair (24818-24840), Main.rand draws in pristine order
			{
				Dust dust = Dust.NewDustDirect(p.position, p.width, p.height, 267, 0f, 0f, 255, default(Color), (float)Main.rand.Next(10, 26) * 0.1f);
				dust.noLight = true;
				dust.noGravity = true;
				dust.velocity *= 0.5f;
				dust.velocity.X = 0f;
				dust.velocity.Y -= 0.5f;
				dust.customData = p;
				dust.velocity.Y--;
				dust.fadeIn = 0.7f + 1.3f * Main.rand.NextFloat();
				dust.scale = 0.7f + 1.3f * Main.rand.NextFloat();
				dust.color = Color.Blue;
				dust.alpha = 200;
				dust.position.Y += 5f;
				Dust dust2 = Dust.CloneDust(dust);
				dust2.noLight = true;
				dust2.noGravity = true;
				dust2.scale *= 0.4f;
				dust2.fadeIn *= 0.4f;
				dust2.color = Color.White;
				handled = true;
				break;
			}
		}
	}

	static partial void ServiceUnit1(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 201000: // pending-inventory lock (24552) + chatOverhead tick (24746)
				if (Main.LocalPlayerHasPendingInventoryActions())
				{
					p.LockGamepadTileInteractions();
				}
				if (p.chatOverhead.timeLeft > 0)
				{
					p.chatOverhead.timeLeft--;
				}
				handled = true;
				break;
			case 201001: // local prologue (24634-24639)
				TileObject.objectPreview.Reset();
				if (DD2Event.DownedInvasionAnyDifficulty)
				{
					p.downedDD2EventAnyDifficulty = true;
				}
				p.autoReuseAllWeapons = Main.SettingsEnabled_AutoReuseAllItems;
				handled = true;
				break;
			case 201002:
				p.IsVoidVaultEnabled = p.HasItem(4131);
				handled = true;
				break;
			case 201003:
				p.doorHelper.Update(p);
				handled = true;
				break;
			case 201004:
				if (p.trashItem.type >= 1522 && p.trashItem.type <= 1527)
				{
					p.trashItem.SetDefaults(0);
				}
				if (p.trashItem.type == 3643)
				{
					p.trashItem.SetDefaults(0);
				}
				handled = true;
				break;
			case 201005:
				if (!p.CanSpectate(p.spectating))
				{
					_unit1SpectateNext ??= typeof(Player).GetMethod("SpectateNextClosestPlayer", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
					_unit1SpectateNext.Invoke(p, null);
				}
				handled = true;
				break;
			case 201006:
				LucyAxeMessage.TryPlayingIdleMessage();
				handled = true;
				break;
			case 201008: // fall cloud scan (25525-25537)
			{
				bool found = false;
				int y = c.Ints[3];
				for (int x = c.Ints[1]; x <= c.Ints[2]; x++)
				{
					Tile tile = Main.tile[x, y];
					if (tile != null && tile.active())
					{
						bool flag8 = tile.type == 19 && tile.frameY / 18 == 49;
						if ((TileID.Sets.Clouds[tile.type] || tile.type == 666) | flag8)
						{
							found = true;
							break;
						}
					}
				}
				result->BoolValue = (byte)(found ? 1 : 0);
				result->IntValue = found ? 1 : 0;
				handled = true;
				break;
			}
			case 201009:
				AchievementsHelper.HandleSpecialEvent(p, 8);
				handled = true;
				break;
			case 201010: // tile target null slots (25599-25610)
			{
				int tx = c.Ints[1], ty = c.Ints[2];
				if (Main.tile[tx - 1, ty] == null)
				{
					Main.tile[tx - 1, ty] = new Tile();
				}
				if (Main.tile[tx + 1, ty] == null)
				{
					Main.tile[tx + 1, ty] = new Tile();
				}
				if (Main.tile[tx, ty] == null)
				{
					Main.tile[tx, ty] = new Tile();
				}
				handled = true;
				break;
			}
			case 201012: // Chest.CanDestroyChest(x, y) for the smart cursor (plan 70, 8c1 part 10; per call; retire with native chests, 8d5)
				result->BoolValue = (byte)(Chest.CanDestroyChest(c.Ints[1], c.Ints[2]) ? 1 : 0);
				result->IntValue = result->BoolValue;
				handled = true;
				break;
			case 201011: // smart cursor lookup (25609-25620): the try/catch around SmartCursorLookup; SmartInteractLookup is case 201013
				// Plan 70, 8c1 part 12 (sub-slice 3): mode 1 = a peer's HeldItem.pick, per call (i2 = Main.player index); no lookup runs.
				if (c.Ints[1] == 1)
				{
					int peer = c.Ints[2];
					result->IntValue = peer >= 0 && peer < Main.player.Length ? Main.player[peer].HeldItem.pick : 0;
					result->BoolValue = (byte)(result->IntValue != 0 ? 1 : 0);
					handled = true;
					break;
				}
				_smartLookupDone = false;
				try
				{
					if (p.whoAmI == Main.myPlayer && !Main.IsCameraTrackingObject)
					{
						// Plan 70, 8c1 part 11 (decision B): repack the context rows at this player's lookup (current peers and NPCs).
						NpcBridge.RepackForLookup();
						PlayerBridge.RepackForLookup();
						bool oracle = SmartCursorOracle.On;
						bool threw = false;
						if (oracle) SmartCursorOracle.Before(p);
						try { SmartCursorHelper.SmartCursorLookup(p); }
						catch { threw = true; throw; }
						finally { if (oracle) SmartCursorOracle.After(threw); }
						_smartLookupDone = true;
					}
				}
				catch
				{
					Main.SmartCursorWanted_GamePad = false;
					Main.SmartCursorWanted_Mouse = false;
				}
				handled = true;
				break;
			case 201013: // SmartInteractLookup (Player.cs 17488), per call, after the lookup (plan 70, 8c1 part 11, decision C; Host-table row in plan 63)
				try
				{
					if (_smartLookupDone) p.SmartInteractLookup();
				}
				catch
				{
					Main.SmartCursorWanted_GamePad = false;
					Main.SmartCursorWanted_Mouse = false;
				}
				_smartLookupDone = false;
				handled = true;
				break;
		}
	}
}
