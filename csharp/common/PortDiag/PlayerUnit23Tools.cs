using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.GameContent.Generation.Dungeon;
using Terraria.GameContent.UI;

namespace Terraria.PortDiag;

// ABI 33 unit 23 `tools` (plans/58, plans/player-itemcheck-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u23_tools.rs. Presentation and service ids 223000..=223999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
//
//   223000 service  if (!Main.GamepadDisableCursorItemIcon) { cursorItemIconEnabled = true; Main.ItemIconCacheUpdate(i1); }
//   223001 service  CanDoWireStuffHere facts: Ints[0] NPC.downedGolemBoss, Ints[1] Main.dualDungeonsSeed,
//                   Ints[2] DungeonGenerationStyles.Temple.WallIsInStyle(i1 wall, includeWindows: true)
//   223002 service  new Item().SetDefaults(i1) given through GetOrDropItem(item, GetItemSettings.ItemCreatedFromItemUsage)
//   223003 service  NPC.ReleaseNPC(i1 x, i2 y, i3 type, i4 style, i5 who)
//   223010 service  Main.tile[i1, i2].liquid = (byte)i3; .liquidType(i4)   (tile grid: the bucket writes)
//   223011 service  i3 = 0 NetMessage.sendWater(i1, i2); 1 Liquid.AddWater(i1, i2)
//   223020 service  wire op i1 at (i2, i3) -> BoolValue: 0..3 WorldGen.PlaceWire/2/3/4, 4 KillActuator, 5 KillWire4,
//                   6 KillWire3, 7 KillWire2, 8 KillWire, 9 PlaceActuator, 10 Wiring.Actuate (Ints[0] = inActive() after)
//   223021 service  the multi-wire tool at (i1, i2): ToolMode without Actuator, SendData(109) on a client or
//                   Wiring.MassWireOperation, ToolMode restored
//   223030 service  Main.projectile[i1]: BoolValue bobber, Ints[0] wet, Floats ai[0], ai[1], localAI[1], localAI[2],
//                   velocity.Y, position.X, position.Y
//   223031 service  Main.projectile[i1] writes by mask i2: 1 ai[0] = f0, 2 ai[1] = f1, 4 velocity.Y = f2, 8 netUpdate2, 16 netUpdate
//   223032 service  IntValue = rare of new Item().SetDefaults(i1)
//   223033 service  NPC.LadyBugKilled(new Vector2(f0, f1), i1 != 0)
//   223034 service  NPC.SpawnOnPlayer(i1, i2)
//   223035 service  fished-out NPC: i3 == 682 unlocks the red slime spawn; NPC.NewNPC(new EntitySource_FishedOut(p), i1, i2, i3);
//                   WorldGen.CheckAchievement_RealEstateAndTownSlimes()
internal static unsafe partial class PlayerBridge
{
	private const int U23CursorIcon = 223000, U23WireFacts = 223001, U23GetOrDropItem = 223002, U23ReleaseNpc = 223003;
	private const int U23TileSetLiquid = 223010, U23WaterSync = 223011, U23WireOp = 223020, U23MassWire = 223021;
	private const int U23BobberRead = 223030, U23BobberWrite = 223031, U23ItemRare = 223032, U23LadyBugKilled = 223033;
	private const int U23SpawnOnPlayer = 223034, U23FishedOutNpc = 223035;

	static partial void PresentationUnit23(Player p, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit23(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		int a1 = c.Ints[1], a2 = c.Ints[2], a3 = c.Ints[3];
		switch (c.Ints[0])
		{
			case U23CursorIcon:
				if (!Main.GamepadDisableCursorItemIcon)
				{
					p.cursorItemIconEnabled = true;
					Main.ItemIconCacheUpdate(a1);
				}
				handled = true;
				return;
			case U23WireFacts:
				result->Ints[0] = NPC.downedGolemBoss ? 1 : 0;
				result->Ints[1] = Main.dualDungeonsSeed ? 1 : 0;
				result->Ints[2] = DungeonGenerationStyles.Temple.WallIsInStyle(a1, includeWindows: true) ? 1 : 0;
				handled = true;
				return;
			case U23GetOrDropItem:
			{
				Item item = new Item();
				item.SetDefaults(a1);
				p.GetOrDropItem(item, GetItemSettings.ItemCreatedFromItemUsage);
				InvalidateContext();
				handled = true;
				return;
			}
			case U23ReleaseNpc:
				NPC.ReleaseNPC(a1, a2, a3, c.Ints[4], c.Ints[5]);
				InvalidateContext(); NpcBridge.InvalidateContext();
				handled = true;
				return;
			case U23TileSetLiquid:
			{
				if (!WorldGen.InWorld(a1, a2)) return;
				Tile tile = Main.tile[a1, a2];
				if (tile == null) return;
				tile.liquid = (byte)a3;
				tile.liquidType(c.Ints[4]);
				handled = true;
				return;
			}
			case U23WaterSync:
				if (a3 == 0) NetMessage.sendWater(a1, a2);
				else Liquid.AddWater(a1, a2);
				handled = true;
				return;
			case U23WireOp:
			{
				int x = a2, y = a3;
				bool r;
				switch (a1)
				{
					case 0: r = WorldGen.PlaceWire(x, y); break;
					case 1: r = WorldGen.PlaceWire2(x, y); break;
					case 2: r = WorldGen.PlaceWire3(x, y); break;
					case 3: r = WorldGen.PlaceWire4(x, y); break;
					case 4: r = WorldGen.KillActuator(x, y); break;
					case 5: r = WorldGen.KillWire4(x, y); break;
					case 6: r = WorldGen.KillWire3(x, y); break;
					case 7: r = WorldGen.KillWire2(x, y); break;
					case 8: r = WorldGen.KillWire(x, y); break;
					case 9: r = WorldGen.PlaceActuator(x, y); break;
					case 10:
						r = Wiring.Actuate(x, y);
						result->Ints[0] = Main.tile[x, y] != null && Main.tile[x, y].inActive() ? 1 : 0;
						break;
					default: return;
				}
				SetBool(result, r);
				InvalidateContext(); NpcBridge.InvalidateContext();
				handled = true;
				return;
			}
			case U23MassWire:
			{
				Point point = new Point(a1, a2);
				WiresUI.Settings.MultiToolMode toolMode = WiresUI.Settings.ToolMode;
				WiresUI.Settings.ToolMode &= ~WiresUI.Settings.MultiToolMode.Actuator;
				if (Main.netMode == 1) NetMessage.SendData(109, -1, -1, null, point.X, point.Y, point.X, point.Y, (int)WiresUI.Settings.ToolMode);
				else Wiring.MassWireOperation(point, point, p);
				WiresUI.Settings.ToolMode = toolMode;
				InvalidateContext(); NpcBridge.InvalidateContext();
				handled = true;
				return;
			}
			case U23BobberRead:
			{
				if (a1 < 0 || a1 >= Main.maxProjectiles || Main.projectile[a1] == null) return;
				Projectile j = Main.projectile[a1];
				SetBool(result, j.bobber);
				result->Ints[0] = j.wet ? 1 : 0;
				result->Floats[0] = j.ai[0]; result->Floats[1] = j.ai[1];
				result->Floats[2] = j.localAI[1]; result->Floats[3] = j.localAI[2];
				result->Floats[4] = j.velocity.Y; result->Floats[5] = j.position.X; result->Floats[6] = j.position.Y;
				handled = true;
				return;
			}
			case U23BobberWrite:
			{
				if (a1 < 0 || a1 >= Main.maxProjectiles || Main.projectile[a1] == null) return;
				Projectile j = Main.projectile[a1];
				if ((a2 & 1) != 0) j.ai[0] = c.Floats[0];
				if ((a2 & 2) != 0) j.ai[1] = c.Floats[1];
				if ((a2 & 4) != 0) j.velocity = new Vector2(j.velocity.X, c.Floats[2]); // velocity is a property in this build
				if ((a2 & 8) != 0) j.netUpdate2 = true;
				if ((a2 & 16) != 0) j.netUpdate = true;
				InvalidateContext();
				handled = true;
				return;
			}
			case U23ItemRare:
			{
				Item item = new Item();
				item.SetDefaults(a1);
				result->IntValue = item.rare;
				handled = true;
				return;
			}
			case U23LadyBugKilled:
				NPC.LadyBugKilled(new Vector2(c.Floats[0], c.Floats[1]), a1 != 0);
				handled = true;
				return;
			case U23SpawnOnPlayer:
				NPC.SpawnOnPlayer(a1, a2);
				InvalidateContext(); NpcBridge.InvalidateContext();
				handled = true;
				return;
			case U23FishedOutNpc:
				if (a3 == 682) NPC.unlockedSlimeRedSpawn = true;
				NPC.NewNPC(new EntitySource_FishedOut(p), a1, a2, a3);
				WorldGen.CheckAchievement_RealEstateAndTownSlimes();
				InvalidateContext(); NpcBridge.InvalidateContext();
				handled = true;
				return;
		}
	}
}
