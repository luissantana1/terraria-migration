using System;
using System.Linq;
using System.Collections.Generic;
using System.Globalization;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.ID;

namespace Terraria.PortDiag;

// The events of a census capture script (plans/72 round 8): `tele X Y`, `equip SLOT TYPE`, `buffs ID:TIME,...`, `kill`, `respawntimer N`, and (sub-step b)
// `give SLOT TYPE STACK`, `stats LIFE LIFEMAX MANA MANAMAX`, `target TILEX FLOORROW`, `clear`, `mount TYPE` (-1 dismounts), `hook TILEX TILEY TYPE`, `killhook`.
// One executor for both sides: the vanilla capture probe (Apply, at the script tick) and the linked host (LinkedLocal.RunScriptEvents) call Run with the
// local player, so the same text does the same thing. Capture-only; nothing here is reachable without a script.
internal static class CensusEvents
{
	private static readonly List<int> Targets = new List<int>();
	private static int _hook = -1;

	internal static bool IsEvent(string kind) =>
		kind == "arena" || kind == "tilerow" || kind == "pocket" || kind == "tileinfo" || kind == "tele" || kind == "equip" || kind == "buffs" || kind == "kill" || kind == "respawntimer" || kind == "give" || kind == "stats"
		|| kind == "spawndiff" || kind == "itemdiff" || kind == "tileuse" || kind == "chestput" || kind == "chests" || kind == "travel" || kind == "cmd" || kind == "say" || kind == "townnpc" || kind == "towns" || kind == "house" || kind == "smart" || kind == "pylon" || kind == "craft" || kind == "reforge" || kind == "itemfx" || kind == "npc" || kind == "projkill" || kind == "target" || kind == "clear" || kind == "mount" || kind == "hook" || kind == "killhook" || kind == "place" || kind == "wire" || kind == "time" || kind == "anchor" || kind == "put" || kind == "leashedcount" || kind == "pstate" || kind == "drop" || kind == "misc" || kind == "mtarget" || kind == "mrest" || kind == "sit" || kind == "sleepat" || kind == "dye" || kind == "killtile" || kind == "randprobe" || kind == "witems" || kind == "placeobj" || kind == "npckill" || kind == "projstatus" || kind == "tilesum" || kind == "npchit" || kind == "npcvfx" || kind == "npcvfxoff";

	internal static void Run(Player p, string[] a)
	{
		var ci = CultureInfo.InvariantCulture;
		switch (a[0])
		{
			case "arena": CensusArena.Build(); Console.WriteLine("[CAP] arena: " + CensusArena.Note);
				goto case "tileinfo";
			case "pocket":
			{
				// A sealed dark cavity: 9x5 air inside a 4-tile stone shell, no walls, no liquid, at tile X Y (top-left of the cavity).
				int px = int.Parse(a[1]), py = int.Parse(a[2]);
				for (int x = px - 4; x <= px + 12; x++) for (int y = py - 4; y <= py + 8; y++)
				{
					Tile t = CensusArena.At(x, y); t.ClearEverything();
					bool inside = x >= px && x < px + 9 && y >= py && y < py + 5;
					if (!inside) { t.type = TileID.Stone; t.active(active: true); }
				}
				for (int x = px - 5; x <= px + 13; x++) for (int y = py - 5; y <= py + 9; y++) if (WorldGen.InWorld(x, y, 2) && Main.tile[x, y].active()) WorldGen.TileFrame(x, y, true, true);
				break;
			}
			case "place":
			{
				// `place X Y TYPE STYLE`: WorldGen.PlaceTile as a player's placement does it (forced, muted), then the frame around it;
				// a door (10) and a chest (21) take Y as their bottom row (the clicked tile) (capture scenes for the hover, 2026-12-20).
				int x = int.Parse(a[1]), y = int.Parse(a[2]), ty = int.Parse(a[3]), st = a.Length > 4 ? int.Parse(a[4]) : 0;
				bool ok = WorldGen.PlaceTile(x, y, ty, mute: true, forced: true, -1, st);
				for (int i = x - 2; i <= x + 3; i++) for (int j = y - 3; j <= y + 2; j++) if (WorldGen.InWorld(i, j, 2) && Main.tile[i, j].active()) WorldGen.TileFrame(i, j, false, true);
				Console.WriteLine("[CAP] place " + x + "," + y + " type " + ty + " style " + st + " ok " + ok + " now " + Main.tile[x, y].type + " active " + Main.tile[x, y].active());
				break;
			}
			case "wire":
			{
				// `wire X0 X1 Y COLOUR`: a horizontal wire run (colour 1 red, 2 blue, 3 green, 4 yellow), as WorldGen.PlaceWire* sets it.
				int x0 = int.Parse(a[1]), x1 = int.Parse(a[2]), y = int.Parse(a[3]), c = int.Parse(a[4]);
				for (int x = x0; x <= x1; x++)
				{
					Tile t = Main.tile[x, y];
					if (c == 1) t.wire(wire: true); else if (c == 2) t.wire2(wire2: true); else if (c == 3) t.wire3(wire3: true); else t.wire4(wire4: true);
				}
				break;
			}
			case "anchor":
			{
				// `anchor X Y TILE ITEM` (capture-only, 10b-6 smoke): a kite anchor (tile 723) or a critter anchor (724) with an item in
				// it, as TEKiteAnchor.DebugPlace does: the tile, TileEntity.Place with the anchor's entity id, InsertItem.
				int x = int.Parse(a[1]), y = int.Parse(a[2]), tile = int.Parse(a[3]), item = int.Parse(a[4]);
				WorldGen.PlaceTile(x, y, tile, mute: true, forced: true);
				Type te = tile == 723 ? typeof(Terraria.GameContent.Tile_Entities.TEKiteAnchor) : typeof(Terraria.GameContent.Tile_Entities.TECritterAnchor);
				int id = Convert.ToInt32(te.GetField("_myEntityID", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Static).GetValue(null));
				var place = typeof(Terraria.DataStructures.TileEntity).GetMethod("Place", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Static, null, new[] { typeof(int), typeof(int), typeof(int) }, null);
				int key = (int)place.Invoke(null, new object[] { x, y, id });
				((Terraria.GameContent.Tile_Entities.TELeashedEntityAnchorWithItem)Terraria.DataStructures.TileEntity.ByID[key]).InsertItem(item);
				Console.WriteLine("[CAP] anchor " + x + "," + y + " tile " + tile + " now " + Main.tile[x, y].type + " entity " + key + " item " + item);
				break;
			}
			case "put":
			{
				// `put X Y SLOT TYPE` (plan 80, V-5): an item on the furniture whose corner is there. A mannequin's slots: 0 to 8 what it wears, 10 to 18 the
				// dyes, 20 what it holds, 30 the pose; a hat rack's: 0 and 1, 10 and 11.
				int x = int.Parse(a[1]), y = int.Parse(a[2]), slot = int.Parse(a[3]), kind = int.Parse(a[4]);
				var at = new Terraria.DataStructures.Point16(x, y);
				if (!Terraria.DataStructures.TileEntity.ByPosition.ContainsKey(at))
				{
					switch (Main.tile[x, y].type)
					{
						case 395: Terraria.DataStructures.TileEntityType<Terraria.GameContent.Tile_Entities.TEItemFrame>.Place(x, y); break;
						case 471: Terraria.DataStructures.TileEntityType<Terraria.GameContent.Tile_Entities.TEWeaponsRack>.Place(x, y); break;
						case 520: Terraria.DataStructures.TileEntityType<Terraria.GameContent.Tile_Entities.TEFoodPlatter>.Place(x, y); break;
						case 698: Terraria.DataStructures.TileEntityType<Terraria.GameContent.Tile_Entities.TEDeadCellsDisplayJar>.Place(x, y); break;
						case 470: Terraria.DataStructures.TileEntityType<Terraria.GameContent.Tile_Entities.TEDisplayDoll>.Place(x, y); break;
						case 475: Terraria.DataStructures.TileEntityType<Terraria.GameContent.Tile_Entities.TEHatRack>.Place(x, y); break;
						default: Console.WriteLine("[CAP] put: no furniture at " + x + "," + y + " (tile " + Main.tile[x, y].type + ")"); return;
					}
				}
				var it = new Item(); if (kind > 0) it.SetDefaults(kind);
				object te = Terraria.DataStructures.TileEntity.ByPosition[at];
				Func<string, System.Reflection.FieldInfo> field = n => te.GetType().GetField(n, System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance);
				if (field("item") != null) field("item").SetValue(te, it);
				else if (slot == 30) field("_pose").SetValue(te, (byte)kind);
				else if (slot == 20) ((Item[])field("_misc").GetValue(te))[0] = it;
				else if (slot >= 10) ((Item[])field("_dyes").GetValue(te))[slot - 10] = it;
				else ((Item[])(field("_equip") ?? field("_items")).GetValue(te))[slot] = it;
				break;
			}
			case "drop":
			{
				// Capture-only (10b-8 GrabItems smoke): `drop DX DY TYPE N`, a world item at the player's center plus (DX, DY) pixels.
				int dx = int.Parse(a[1]), dy = int.Parse(a[2]), ty = int.Parse(a[3]), n = int.Parse(a[4]);
				int w = Item.NewItem(new Terraria.DataStructures.EntitySource_DebugCommand(), (int)p.Center.X + dx, (int)p.Center.Y + dy, 0, 0, ty, n);
				Main.item[w].velocity = Vector2.Zero;
				Console.WriteLine("[CAP] drop " + ty + "x" + n + " row " + w + " at " + Main.item[w].position);
				break;
			}
			case "misc": { int slot = int.Parse(a[1]), ty = int.Parse(a[2]); p.miscEquips[slot] = new Item(); if (ty > 0) p.miscEquips[slot].SetDefaults(ty); break; } // capture-only: miscEquips[SLOT] = TYPE
			case "mtarget": p.MinionAttackTargetNPC = Targets.Count > 0 ? Targets[Targets.Count - 1] : -1; break; // capture-only: the last `target` NPC
			case "mrest": p.MinionRestTargetPoint = p.Center + new Vector2(float.Parse(a[1]), float.Parse(a[2])); break; // capture-only
			case "sit": p.sitting.SitDown(p, int.Parse(a[1]), int.Parse(a[2])); break; // capture-only: as the interact on a seat tile does
			case "sleepat": p.sleeping.StartSleeping(p, int.Parse(a[1]), int.Parse(a[2])); break; // capture-only: as the interact on a bed does
			case "dye": { int slot = int.Parse(a[1]), ty = int.Parse(a[2]); p.dye[slot] = new Item(); if (ty > 0) p.dye[slot].SetDefaults(ty); break; } // capture-only: dye[SLOT] = TYPE
			case "killtile": { int x = int.Parse(a[1]), y = int.Parse(a[2]); int before = Main.tile[x, y].type; bool act = Main.tile[x, y].active(); WorldGen.KillTile(x, y); Console.WriteLine("[CAP] killtile " + x + "," + y + " type " + before + " active " + act + " now " + Main.tile[x, y].active()); break; } // capture-only
			case "randprobe": Console.WriteLine("[CAP] randprobe " + Main.rand.Next(1 << 30)); break; // capture-only: one draw, shows the shared stream's position
			case "witems": { var sb2 = new System.Text.StringBuilder("[CAP] witems"); for (int i = 0; i < Main.maxItems; i++) if (Main.item[i].active) sb2.Append(" " + Main.item[i].type + "x" + Main.item[i].stack); Console.WriteLine(sb2.ToString()); break; } // capture-only: the active world items
#if !VANILLA_CAPTURE // these events print the port's call counters
			case "npckill": { // capture-only: spawn COUNT NPCs of TYPE beside the player and kill each through checkDead (NPCLoot); prints the new world items with prefix, then removes them
				int ty = int.Parse(a[1]), cnt = int.Parse(a[2]);
				var before = new bool[Main.maxItems]; for (int i = 0; i < Main.maxItems; i++) before[i] = Main.item[i].active;
				var nbefore = new bool[Main.maxNPCs]; for (int i = 0; i < Main.maxNPCs; i++) nbefore[i] = Main.npc[i].active;
				for (int k = 0; k < cnt; k++) {
					int n = NPC.NewNPC(new EntitySource_DebugCommand(), (int)p.Center.X + 64, (int)p.Center.Y, ty);
					if (n < 0 || n >= Main.maxNPCs) continue;
					NPC nn = Main.npc[n]; nn.life = 0; nn.checkDead();
					if (nn.active) nn.active = false;
				}
				var sb3 = new System.Text.StringBuilder("[CAP] npckill " + ty + " x" + cnt + " items");
				for (int i = 0; i < Main.maxItems; i++) if (Main.item[i].active && !before[i]) { sb3.Append(" " + Main.item[i].type + "x" + Main.item[i].stack + "p" + Main.item[i].prefix); Main.item[i].TurnToAir(); }
				for (int i = 0; i < Main.maxNPCs; i++) if (Main.npc[i].active && !nbefore[i]) { sb3.Append(" npc" + Main.npc[i].type); Main.npc[i].active = false; }
				Console.WriteLine(sb3.ToString()); DropBridge.Report(); break; }
			case "craft": { // capture-only (10b-11): `craft TYPE WORD`, a kind 11 command for the first recipe that makes TYPE; prints the cursor and the stock
				int ty = int.Parse(a[1]), ri = Array.FindIndex(Main.recipe, q => q.createItem.type == ty);
				LinkedLocal.SlotCommand(p, 11, ri, 0, int.Parse(a[2]));
				var sb4 = new System.Text.StringBuilder("[CAP] craft " + ty + " recipe " + ri + " cursor " + Main.mouseItem.type + "x" + Main.mouseItem.stack + "p" + Main.mouseItem.prefix + " inventory");
				for (int i = 0; i < 58; i++) if (p.inventory[i].type != 0) sb4.Append(" " + i + ":" + p.inventory[i].type + "x" + p.inventory[i].stack + "p" + p.inventory[i].prefix);
				Console.WriteLine(sb4); break; }
			case "reforge": { // capture-only (10b-11): `reforge TYPE PRICE`, TYPE in the open reforge slot and a kind 12 command
				Main.InReforgeMenu = true; Main.reforgeItem = new Item(); Main.reforgeItem.SetDefaults(int.Parse(a[1]));
				long before = Utils.CoinsCount(out bool _, p.inventory, 58, 57, 56, 55, 54);
				LinkedLocal.SlotCommand(p, 12, int.Parse(a[2]), 0, 3);
				Console.WriteLine("[CAP] reforge " + Main.reforgeItem.type + " prefix " + Main.reforgeItem.prefix + " coins " + before + " -> " + Utils.CoinsCount(out bool _, p.inventory, 58, 57, 56, 55, 54));
				Main.reforgeItem = new Item(); Main.InReforgeMenu = false; break; }
			case "itemfx": Console.WriteLine("[CAP] itemfx " + ItemFxBridge.Counters()); break; // capture-only (10b-11): runs of the native item services
			case "tileuse": Console.WriteLine("[CAP] tileuse native calls " + TileUseBridge.Calls + " did " + TileUseBridge.Used + " spawn " + p.SpawnX + "," + p.SpawnY + " sleeping " + p.sleeping.isSleeping + " chest " + p.chest + " sign " + p.sign + " inventory " + Main.playerInventory + " clothes " + Main.clothesWindow + " cart " + p.mount.Cart + " at " + (int)p.position.X + "," + (int)p.position.Y + " item1 " + p.inventory[1].type + "x" + p.inventory[1].stack); break; // capture-only (10b-12a): the native tile clicks
			case "chestput": { int c = Chest.FindChest(int.Parse(a[1]), int.Parse(a[2])), k = int.Parse(a[3]); if (c < 0) { Console.WriteLine("[CAP] chestput: no chest at " + a[1] + "," + a[2]); break; } Main.chest[c].item[k].SetDefaults(int.Parse(a[4])); Main.chest[c].item[k].stack = int.Parse(a[5]); break; } // capture-only (10b-12b): `chestput X Y SLOT TYPE N`
			case "chests": { // capture-only (10b-12b): `chests X0 X1`, the chests of these columns above row 300 with their items, and the native counters
				var sb5 = new System.Text.StringBuilder("[CAP] chests");
				for (int i = 0; i < Main.chest.Length; i++)
				{
					Chest c = Main.chest[i]; if (c == null || c.x < int.Parse(a[1]) || c.x > int.Parse(a[2]) || c.y > 300) continue;
					sb5.Append(" | " + i + "@" + c.x + "," + c.y + " frame " + Main.tile[c.x, c.y].frameX);
					for (int k = 0; k < c.maxItems; k++) if (c.item[k].type != 0) sb5.Append(" " + k + ":" + c.item[k].type + "x" + c.item[k].stack);
				}
				Console.WriteLine(sb5); Console.WriteLine(ChestUseBridge.Report()); break; }
			case "travel": { // capture-only (10b-12b): `travel X Y`, a merchant (17) housed at (X, Y), then WorldGen.SpawnTravelNPC
				int n = NPC.NewNPC(new EntitySource_DebugCommand(), int.Parse(a[1]) * 16, int.Parse(a[2]) * 16, 17); Main.npc[n].homeless = false; Main.npc[n].homeTileX = int.Parse(a[1]); Main.npc[n].homeTileY = int.Parse(a[2]);
				WorldGen.SpawnTravelNPC();
				foreach (NPC q in Main.npc) if (q.active && q.type == 368) Console.WriteLine("[CAP] travel " + q.position + " home " + q.homeTileX + "," + q.homeTileY + " dir " + q.direction + " shop " + string.Join(",", Main.travelShop.Where(v => v != 0)));
				Main.npc[n].active = false; break; }
			case "say": { // capture-only (10b-13): `say WORD...`, the chat text as the client sends it; prints the newest lines of the monitor
				ClientActions.Say(string.Join(" ", a, 1, a.Length - 1));
				Console.WriteLine("[CAP] say " + LinkedLocal.ChatLines(4)); break; }
#endif
			case "house": { // capture-only (10b-12c): `house X FLOOR`, a valid room 12 wide with its floor's top row at FLOOR (the last free row), a door on the left
				int hx = int.Parse(a[1]), fy = int.Parse(a[2]);
				for (int x = hx; x < hx + 12; x++) for (int y = fy - 7; y <= fy; y++)
				{
					bool side = x == hx || x == hx + 11;
					if (y == fy - 7 || side && !(x == hx && y > fy - 3)) WorldGen.PlaceTile(x, y, 30, mute: true, forced: true);
					else if (!side) WorldGen.PlaceWall(x, y, 4, true);
				}
				WorldGen.PlaceTile(hx, fy, 10, mute: true, forced: true); WorldGen.PlaceTile(hx + 4, fy, 14, mute: true, forced: true); WorldGen.PlaceTile(hx + 7, fy, 15, mute: true, forced: true); WorldGen.PlaceTile(hx + 5, fy - 4, 4, mute: true, forced: true);
				WorldGen.RangeFrame(hx - 1, fy - 8, hx + 12, fy + 1);
				Console.WriteLine("[CAP] house " + WorldGen.StartRoomCheck(hx + 5, fy - 2) + " needs " + WorldGen.RoomNeeds()); break; }
			case "townnpc": { int n = NPC.NewNPC(new EntitySource_WorldGen(), (int)p.position.X + int.Parse(a[2]) * 16, (int)p.position.Y, int.Parse(a[1])); Main.npc[n].homeless = true; Console.WriteLine("[CAP] townnpc " + a[1] + " slot " + n); break; } // capture-only (10b-12c): `townnpc TYPE DX`
#if !VANILLA_CAPTURE
			case "towns": { var sb3 = new System.Text.StringBuilder("[CAP] towns accepted " + TownFeed.Accepted + " calls " + TownRoomsBridge.Calls); // capture-only (10b-12c): the town NPCs and rooms
				for (int i = 0; i < Main.maxNPCs; i++) if (Main.npc[i].active && Main.npc[i].townNPC) { NPC n = Main.npc[i]; bool has = WorldGen.TownManager.HasRoom(n.type, out Point rp); sb3.Append(" | " + n.type + (n.homeless ? " homeless" : " home " + n.homeTileX + "," + n.homeTileY) + (has ? " room " + rp.X + "," + rp.Y : "") + " status " + WorldGen.TownManager.GetHouseholdStatus(n)); }
				Console.WriteLine(sb3); break; }
			case "smart": Console.WriteLine("[CAP] smart cursor " + Main.SmartCursorShowing + " " + Main.SmartCursorX + "," + Main.SmartCursorY + " target " + Player.tileTargetX + "," + Player.tileTargetY + " interact " + Main.SmartInteractShowingGenuine + " " + Main.SmartInteractShowingFake + " " + Main.SmartInteractX + "," + Main.SmartInteractY + " npc " + Main.SmartInteractNPC + " proj " + Main.SmartInteractProj + " tiles " + Main.SmartInteractTileCoords.Count + "/" + Main.SmartInteractTileCoordsSelected.Count + " native " + SmartCursorOracle.LiveCalls + " " + SmartInteractBridge.Calls); break; // capture-only (10b-5)
			case "cmd": LinkedLocal.SlotCommand(p, int.Parse(a[1]), int.Parse(a[2]), int.Parse(a[3]), int.Parse(a[4])); break; // capture-only (10b-12a): `cmd KIND I0 I1 I2`, one command record
			case "pylon": { // capture-only (10b-12a): `pylon X Y`, a universal pylon with its foot at (X, Y) in the system's list
				int x = int.Parse(a[1]), y = int.Parse(a[2]); bool ok = WorldGen.PlaceObject(x, y, 597, false, 8);
				GameContent.Tile_Entities.TETeleportationPylon.Place(x - 1, y - 3); Main.PylonSystem.RequestImmediateUpdate();
				Console.WriteLine("[CAP] pylon " + x + "," + y + " ok " + ok + " listed " + Main.PylonSystem.Pylons.Count); break; }
			case "itemdiff": ItemFxDiff.Run(p, int.Parse(a[1]), int.Parse(a[2])); break; // capture-only (10b-11): the item services, crafting and the reforge against vanilla, then the process ends
			case "spawndiff": SpawnDiff.Run(p, int.Parse(a[1]), int.Parse(a[2])); break; // capture-only (10b-10b): native spawning against vanilla's, then the process ends
			case "npchit": { // capture-only (10b-10a): spawn COUNT NPCs of TYPE beside the player, StrikeNPC each once with DMG and once to death (HitEffect
				// both times); prints the native HitEffect counters and one Main.rand draw (the stream's position), then removes the drops and leftovers
				int ty = int.Parse(a[1]), cnt = int.Parse(a[2]), dmg = int.Parse(a[3]);
				var before = new bool[Main.maxItems]; for (int i = 0; i < Main.maxItems; i++) before[i] = Main.item[i].active;
				var nbefore = new bool[Main.maxNPCs]; for (int i = 0; i < Main.maxNPCs; i++) nbefore[i] = Main.npc[i].active;
				long c0 = NpcHitBridge.Calls, d0 = NpcHitBridge.Declined;
				var lives = new System.Text.StringBuilder();
				for (int k = 0; k < cnt; k++) {
					int n = NPC.NewNPC(new EntitySource_DebugCommand(), (int)p.Center.X + 64 + 24 * k, (int)p.Center.Y, ty);
					if (n < 0 || n >= Main.maxNPCs) continue;
					NPC nn = Main.npc[n];
					nn.StrikeNPC(dmg, 0f, k % 2 == 0 ? 1 : -1);
					lives.Append(" " + nn.life + "/" + nn.lifeMax);
					if (nn.active) nn.StrikeNPC(nn.life + nn.defense * 2 + 9999, 0f, k % 2 == 0 ? -1 : 1);
					if (nn.active) nn.active = false;
				}
				for (int i = 0; i < Main.maxItems; i++) if (Main.item[i].active && !before[i]) Main.item[i].TurnToAir();
				for (int i = 0; i < Main.maxNPCs; i++) if (Main.npc[i].active && !nbefore[i]) Main.npc[i].active = false;
				Console.WriteLine("[CAP] npchit " + ty + " x" + cnt + " dmg " + dmg + " lives" + lives + " native " + (NpcHitBridge.Calls - c0) + " declined " + (NpcHitBridge.Declined - d0) + " rand " + Main.rand.Next(1 << 30));
				break; }
			case "npcvfxoff": NpcVfxBridge.Off(); break; // capture-only: the NPC effects of 10b-10c/d go back to the managed bodies
			case "npcvfx": { // capture-only (10b-10c/d): one NPC of TYPE beside the player with the buffs of SET (0, 1; 2 is shimmer), TICKS times UpdateNPC with
				// UpdateNPC_CastLights and the teleport styles between, then killed through checkDead (NPCLoot); prints its state, the native calls and a draw
				int ty = int.Parse(a[1]), set = int.Parse(a[2]), ticks = int.Parse(a[3]);
				var before = new bool[Main.maxItems]; for (int i = 0; i < Main.maxItems; i++) before[i] = Main.item[i].active;
				var nbefore = new bool[Main.maxNPCs]; for (int i = 0; i < Main.maxNPCs; i++) nbefore[i] = Main.npc[i].active;
				long v0 = NpcVfxBridge.Calls;
				int n = NPC.NewNPC(new EntitySource_DebugCommand(), (int)p.Center.X + 64, (int)p.Center.Y, ty);
				var sb4 = new System.Text.StringBuilder("[CAP] npcvfx " + ty + " set " + set);
				if (n >= 0 && n < Main.maxNPCs) {
					NPC nn = Main.npc[n]; nn.life = nn.lifeMax = 1000000;
					var cast = typeof(NPC).GetMethod("UpdateNPC_CastLights", System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.NonPublic);
					int[] ids = set == 0 ? new[] { 20, 70, 24, 323, 44, 39, 153, 189, 119, 120, 103 } : set == 1 ? new[] { 324, 203, 204, 165, 186, 137, 320, 30, 24, 169 } : new[] { 353 };
					foreach (int id in ids) { nn.buffImmune[id] = false; nn.AddBuff(id, 100000); }
					HitFeed.Begin();
					try {
						for (int k = 0; k < ticks && nn.active; k++) {
							if (k % 20 == 0) { nn.teleportTime = 1f; nn.teleportStyle = new[] { 0, 4, 12, 13 }[k / 20 % 4]; nn.lastPortalColorIndex = k; nn.ForcePartyHatOn = false; }
							if (!NPCID.Sets.IsGoldCritter[nn.type]) cast.Invoke(nn, null); // vanilla's Lighting.GetColor has no engine on a server
							if (k % 10 == 0) sb4.Append(" r" + Main.rand.Next(1000));
							nn.UpdateNPC(n);
						}
						sb4.Append(" type " + nn.type + " active " + nn.active + " life " + nn.life + " pos " + nn.position.X.ToString("R") + "," + nn.position.Y.ToString("R") + " shimmer " + nn.shimmerTransparency.ToString("R") + " tp " + nn.teleportTime.ToString("R") + " alt " + nn.altTexture);
						if (nn.active) { nn.playerInteraction[p.whoAmI] = true; nn.life = 0; nn.checkDead(); }
					} finally { HitFeed.End(); }
				}
				sb4.Append(" items");
				for (int i = 0; i < Main.maxItems; i++) if (Main.item[i].active && !before[i]) { sb4.Append(" " + Main.item[i].type + "x" + Main.item[i].stack); Main.item[i].TurnToAir(); }
				for (int i = 0; i < Main.maxNPCs; i++) if (Main.npc[i].active && !nbefore[i]) Main.npc[i].active = false;
				Console.WriteLine(sb4 + " native " + (NpcVfxBridge.Calls - v0) + " rand " + Main.rand.Next(1 << 30));
				break; }
			case "projstatus": Console.WriteLine("[CAP] projstatus native player " + ProjStatusBridge.CallsPlayer + " pvp " + ProjStatusBridge.CallsPvP + " selfhurt " + ProjStatusBridge.CallsSelfHurt + " life " + p.statLife + " buffs " + string.Join(",", System.Linq.Enumerable.Where(p.buffType, b => b > 0))); break; // capture-only: the 10b-9e native call counters
			case "tilesum": { // capture-only: active tiles, walls and an FNV hash of (type, active, wall, frames, slope) over a box
				int x0 = int.Parse(a[1]), y0 = int.Parse(a[2]), x1 = int.Parse(a[3]), y1 = int.Parse(a[4]); int act = 0, walls = 0; uint h = 2166136261;
				for (int x = x0; x <= x1; x++) for (int y = y0; y <= y1; y++) { Tile t = Main.tile[x, y]; if (t.active()) act++; if (t.wall != 0) walls++; foreach (int v in new[] { t.active() ? t.type : -1, t.wall, t.frameX, t.frameY, t.slope(), t.liquid, t.liquidType(), (t.wire() ? 1 : 0) | (t.wire2() ? 2 : 0) | (t.actuator() ? 4 : 0) }) { h ^= (uint)v; h *= 16777619; } }
				Console.WriteLine("[CAP] tilesum " + x0 + "," + y0 + ".." + x1 + "," + y1 + " active " + act + " walls " + walls + " hash " + h.ToString("x8") + " explode " + ProjExplodeBridge.Calls + " burst " + ProjBurstBridge.Calls + " newnpc " + NpcNewBridge.CallsNew + " release " + NpcNewBridge.CallsRelease + " placeliquid " + LiquidPlaceBridge.CallsPlace + " addwater " + LiquidPlaceBridge.CallsAdd + " tee " + GolfTeeBridge.CallsTee + " club " + GolfTeeBridge.CallsClub + " golfburst " + ProjBurstBridge.GolfCalls + " killtile " + TileKillBridge.Calls + " walldust " + WallKillBridge.CallsDust + " wallsound " + WallKillBridge.CallsSound + " killwall " + WallKillBridge.CallsKill + " hittile " + HitTileBridge.Calls + " cankill " + TileKillBridge.CallsCanKill + " wire " + TileKillBridge.CallsWire + " visuals " + PlayerVisualsBridge.Calls + " misc " + PlayerMiscBridge.Calls + " npchit " + NpcHitBridge.Calls); break; }
#endif
			case "placeobj": { int x = int.Parse(a[1]), y = int.Parse(a[2]), t = int.Parse(a[3]), st = int.Parse(a[4]), dir = int.Parse(a[5]); bool ok = WorldGen.PlaceObject(x, y, t, false, st, 0, -1, dir); Tile tl = Main.tile[x, y]; Console.WriteLine("[CAP] placeobj " + x + "," + y + " type " + t + " style " + st + " dir " + dir + " ok " + ok + " now " + tl.type + " active " + tl.active() + " frame " + tl.frameX + "," + tl.frameY); break; } // capture-only: WorldGen.PlaceObject (TileObject.CanPlace and Place)
			case "pstate":
			{
				// Capture-only (10b-8 smoke): the buffs, the mount and the stacks of inventory slots 0-9.
				var sb = new System.Text.StringBuilder("[CAP] pstate buffs");
				for (int i = 0; i < p.buffType.Length; i++) if (p.buffType[i] > 0) sb.Append(" " + p.buffType[i] + ":" + p.buffTime[i]);
				sb.Append(" mount " + p.mount.Type + " inv");
				for (int i = 0; i < 10; i++) sb.Append(" " + p.inventory[i].type + "x" + p.inventory[i].stack);
				int used = 0; for (int i = 0; i < 50; i++) if (p.inventory[i].type > 0) used++;
				sb.Append(" used " + used + " coins"); for (int i = 50; i < 54; i++) sb.Append(" " + p.inventory[i].type + "x" + p.inventory[i].stack);
				sb.Append(" proj");
				for (int i = 0; i < Main.maxProjectiles; i++) if (Main.projectile[i].active && Main.projectile[i].owner == p.whoAmI) sb.Append(" " + Main.projectile[i].type + "@" + (int)Main.projectile[i].ai[0]);
				int wi = 0; for (int i = 0; i < Main.maxItems; i++) if (Main.item[i].active) wi++;
				sb.Append(" life " + p.statLife + "/" + p.statLifeMax + " mana " + p.statMana + "/" + p.statManaMax + " worldItems " + wi);
				sb.Append(" mt " + p.MinionAttackTargetNPC + " mr " + (int)p.MinionRestTargetPoint.X + "," + (int)p.MinionRestTargetPoint.Y);
				sb.Append(" sit " + p.sitting.isSitting + " sleep " + p.sleeping.isSleeping + ":" + p.sleeping.timeSleeping + " rot " + p.fullRotation.ToString("0.##"));
				sb.Append(" sel " + p.selectedItem);
				sb.Append(" dyes " + p.cHead + "," + p.cBody + "," + p.cLegs + "," + p.cWings + "," + p.cShoe + "," + p.cBack + "," + p.cShield);
				sb.Append(" stool " + p.portableStoolInfo.IsInUse + " h " + p.height);
				sb.Append(" grapCount " + p.grapCount + " torchLuck " + p.torchLuck.ToString("0.###"));
				Console.WriteLine(sb.ToString());
				break;
			}
#if !VANILLA_CAPTURE
			case "leashedcount":
				// Capture-only (10b-6 smoke): the native leashed entity count, or the managed one when the native path is off.
				Console.WriteLine("[CAP] leashed entities: " + (LeashedBridge.Live ? "native " + LeashedBridge.Count() : "managed"));
				break;
#endif
			case "time":
				// `time T DAY`: the world clock (capture-only, 10b-4a smoke: crossing dusk and dawn runs StartNight and StartDay).
				Main.time = double.Parse(a[1], ci); Main.dayTime = a[2] == "1";
				if (a.Length > 3) Main.checkForSpawns = int.Parse(a[3]); // `time T DAY CHECK`: the town spawn counter (10b-4b smoke)
				break;
			case "tilerow":
				for (int x = CensusArena.Ax + 100; x <= CensusArena.Ax + 140; x += 3) { Tile t = Main.tile[x, CensusArena.TrackRow]; Console.WriteLine("[CAP] track " + x + " type " + t.type + " frame " + t.frameX + "," + t.frameY + " active " + t.active()); }
				foreach (NPC n in Main.npc) if (n.active) Console.WriteLine("[CAP] npc " + n.type + " " + n.position + " " + n.width + "x" + n.height);
				foreach (WorldItem it in Main.item) if (it.active) Console.WriteLine("[CAP] item " + it.type + " " + it.position);
				foreach (Projectile pr in Main.projectile) if (pr.active) Console.WriteLine("[CAP] proj " + pr.type + " " + pr.position);
				for (int x = CensusArena.Ax; x <= CensusArena.Ax + 152; x++) for (int y = CensusArena.Floor - 14; y < CensusArena.Floor; y++) { Tile t = Main.tile[x, y]; if (t.active() && t.type != 38 && t.type != 19 && t.type != 213) Console.WriteLine("[CAP] row " + x + "," + y + " type " + t.type + " frame " + t.frameX + "," + t.frameY); }
				break;
			case "tileinfo":
				foreach (var (dx, dy, nm) in new[] { (10, -14, "ceiling"), (5, -8, "rope"), (10, 0, "floor"), (70, -8, "platform") })
				{ Tile t = Main.tile[CensusArena.Ax + dx, CensusArena.Floor + dy]; Console.WriteLine("[CAP] tile " + nm + " type " + t.type + " frame " + t.frameX + "," + t.frameY + " nr " + t.frameNumber() + " bt " + t.blockType() + " active " + t.active()); }
				break;
			case "tele":
				p.position = new Vector2(float.Parse(a[1], ci), float.Parse(a[2], ci));
				p.velocity = Vector2.Zero; p.fallStart = (int)(p.position.Y / 16f); p.fallStart2 = p.fallStart;
				p.statLife = p.statLifeMax2 > 0 ? p.statLifeMax2 : p.statLifeMax; p.immune = false; p.immuneTime = 0;
				break;
			case "equip": { int slot = int.Parse(a[1]), ty = int.Parse(a[2]); p.armor[slot] = new Item(); if (ty > 0) p.armor[slot].SetDefaults(ty); break; }
			case "buffs":
				for (int i = 0; i < p.buffType.Length; i++) p.DelBuff(0);
				if (a.Length > 1) foreach (string b in a[1].Split(',')) { string[] bt = b.Split(':'); p.AddBuff(int.Parse(bt[0]), int.Parse(bt[1])); }
				break;
			case "kill": p.KillMe(PlayerDeathReason.ByCustomReason("PLAYER_CENSUS"), 9999.0, 0); break;
			case "respawntimer": p.respawnTimer = int.Parse(a[1]); break;
			case "give":
			{
				int slot = int.Parse(a[1]), ty = int.Parse(a[2]), n = int.Parse(a[3]);
				p.inventory[slot] = new Item();
				if (ty > 0) { p.inventory[slot].SetDefaults(ty); p.inventory[slot].stack = n; }
				if (slot == 0 && ty > 0) p.selectedItemState.Select(0);
				if (Environment.GetEnvironmentVariable("CAP_DEBUG_GIVE") == "1") Console.WriteLine("[CAP] give slot " + slot + " type " + ty + " now " + p.inventory[slot].type + " name " + p.inventory[slot].Name + " selected " + p.selectedItem);
				break;
			}
			case "stats":
				p.statLife = int.Parse(a[1]); p.statLifeMax = int.Parse(a[2]); p.statMana = int.Parse(a[3]); p.statManaMax = int.Parse(a[4]);
				break;
			case "target":
			{
				int tx = int.Parse(a[1]), fr = int.Parse(a[2]);
				int n = NPC.NewNPC(new EntitySource_DebugCommand(), tx * 16 + 8, fr * 16, NPCID.BlueSlime);
				if (n < 0 || n >= Main.maxNPCs) break;
				NPC npc = Main.npc[n];
				npc.lifeMax = npc.life = 5000; npc.knockBackResist = 0f;
				Targets.Add(n);
				break;
			}
#if !VANILLA_CAPTURE // the port's own bridges and feeds
			case "projkill": { // capture-only (effects scene): one projectile of TYPE killed 400 px above the player; the hit feed prints what its death sent
				for (int j = 0; j < Main.maxProjectiles; j++) Main.projectile[j].active = false;
				int j2 = Projectile.NewProjectile(new EntitySource_DebugCommand(), p.Center.X, p.Center.Y - 400f, 3f, -2f, int.Parse(a[1]), 10, 1f, p.whoAmI);
				if (j2 < 0 || j2 >= Main.maxProjectiles) break;
				HitFeed.Tag = a[1]; Main.projectile[j2].Kill();
				break; }
#endif
			case "npc": { // capture-only (effects scene): one lasting NPC of TYPE at DX, DY from the player, life 5000, with BUFF (0: none); `clear` removes it
				int n = NPC.NewNPC(new EntitySource_DebugCommand(), (int)p.Center.X + int.Parse(a[2]), (int)p.Center.Y + int.Parse(a[3]), int.Parse(a[1]));
				if (n < 0 || n >= Main.maxNPCs) break;
				NPC npc = Main.npc[n]; npc.lifeMax = npc.life = 5000;
				int bf = int.Parse(a[4]); if (bf > 0) { npc.buffImmune[bf] = false; npc.AddBuff(bf, 100000); }
				Targets.Add(n);
				break; }
			case "clear":
				p.channel = false; p.itemAnimation = p.itemAnimationMax = 0; p.itemTime = p.itemTimeMax = 0;
				for (int j = 0; j < Main.maxProjectiles; j++) if (Main.projectile[j].active && Main.projectile[j].owner == p.whoAmI) Main.projectile[j].Kill();
				foreach (int n in Targets) if (Main.npc[n].active) Main.npc[n].active = false;
				Targets.Clear();
				break;
			case "mount":
			{
				int t = int.Parse(a[1]);
				if (t < 0) { if (p.mount.Active) p.mount.Dismount(p); }
				else p.mount.SetMount(t, p);
				break;
			}
			case "hook":
			{
				int tx = int.Parse(a[1]), ty = int.Parse(a[2]), type = int.Parse(a[3]);
				int h = Projectile.NewProjectile(new EntitySource_DebugCommand(), tx * 16 + 8, ty * 16 + 8, 0f, 0f, type, 0, 0f, p.whoAmI);
				if (h >= 0 && h < Main.maxProjectiles) { Main.projectile[h].ai[0] = 2f; _hook = h; }
				break;
			}
			case "killhook":
				if (_hook >= 0 && _hook < Main.maxProjectiles && Main.projectile[_hook].active && Main.projectile[_hook].aiStyle == 7) Main.projectile[_hook].Kill();
				_hook = -1;
				break;
		}
	}
}
