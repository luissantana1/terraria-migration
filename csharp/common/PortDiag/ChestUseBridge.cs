using System;
using System.Collections.Generic;
using System.Reflection;
using System.Runtime.ExceptionServices;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.Chat;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Achievements;
using Terraria.ID;
using Terraria.Localization;
using Terraria.ObjectData;
using Terraria.UI;

namespace Terraria.PortDiag;

// Plan 72, 10b-12b: the chest writers of the world (placing, locking, destroying, the hopper, the chest-fed extractinator, the gas trap and crystals in
// chests), `WorldGen.SpawnTravelNPC`, `Place3x2` and the minecart track switches run natively (`terraria_rs` `chest_use`; entries and op codes in its
// `entry` and `op`). The rewriter mode `chest-use-native` hooks the methods under `Live`. A host exception stops the native side at once and is
// rethrown as it was.
internal static unsafe class ChestUseBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int a, int b, int* args);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_chest_use(int entry, int* args, int* result, IntPtr host);

	private const int THREW = int.MinValue;
	private const int Entries = 21;
	private static int _ready = -1;
	private static HostOp _op;
	private static IntPtr _opPtr;
	private static Exception _pending;
	private static Chest _chest;
	private static WorldItem _item;
	private static TileObject _object;
	private static Dictionary<Point, Chest> _byCoords;
	private static Func<int, int, int, bool> _checkMech;
	private static FieldInfo _trackType;
	internal static readonly long[] Calls = new long[Entries];

	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				const BindingFlags flags = BindingFlags.Static | BindingFlags.NonPublic;
				_byCoords = (Dictionary<Point, Chest>)typeof(Chest).GetField("_chestsByCoords", flags).GetValue(null);
				_checkMech = (Func<int, int, int, bool>)Delegate.CreateDelegate(typeof(Func<int, int, int, bool>), typeof(Wiring).GetMethod("CheckMech", flags));
				_trackType = typeof(Minecart).GetField("_trackType", flags);
				if (_byCoords == null || _trackType == null) throw new MissingMemberException("private chest or track fields");
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				int r = 0;
				if (trs_chest_use(0, &r, &r, IntPtr.Zero) != 1) throw new InvalidOperationException("chest_use entry check");
				_ready = 1;
				Console.WriteLine("[CHEST-USE] chest writers, the merchant's arrival and track switches run natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[CHEST-USE] native chest writers unavailable, stay managed: " + e.Message);
				return false;
			}
		}
	}

	private static int Bits(float f) => *(int*)&f;

	private static int ReadTile(Tile t, int* args)
	{
		if (t == null) return -1;
		int type = t.type;
		args[0] = t.frameX; args[1] = t.frameY; args[2] = t.liquid;
		args[3] = (t.active() ? 1 : 0) | (t.nactive() ? 2 : 0) | (Main.tileSolid[type] ? 4 : 0) | (Main.tileSolidTop[type] ? 8 : 0) | (TileID.Sets.Boulders[type] ? 16 : 0) | (TileID.Sets.BasicChest[type] ? 32 : 0);
		return type;
	}

	private static int BindChest(Chest c, int* args)
	{
		if (c == null) return -1;
		_chest = c;
		args[0] = c.x; args[1] = c.y; args[2] = c.maxItems; args[3] = c.index;
		return c.maxItems;
	}

	private static int Op(int op, int a, int b, int* args)
	{
		try
		{
			switch (op)
			{
			case 1: return ReadTile(Main.tile[a, b], args);
			case 2: return ReadTile(Framing.GetTileSafely(a, b), args);
			case 3: return WorldGen.SolidTile(a, b) ? 1 : 0;
			case 4: return WorldGen.SolidTile2(a, b) ? 1 : 0;
			case 5: return WorldGen.InvalidTileForPilesOrSpeleothems(a, b) ? 1 : 0;
			case 6: return TileID.Sets.Campfires[a] ? 1 : 0;
			case 7:
			{
				Tile t = Main.tile[a, b];
				t.active(active: true);
				t.frameY = (short)args[2];
				t.frameX = (short)args[1];
				t.type = (ushort)args[0];
				if (args[3] != 0) t.halfBrick(halfBrick: false);
				return 0;
			}
			case 8: { Tile t = Main.tile[a, b]; t.frameX = (short)(t.frameX + args[0]); return 0; }
			case 9: Chest.CreateWorldChest(a, args[0], args[1]); return 0;
			case 10: return BindChest(a < 0 ? _chest : Main.chest[a], args);
			case 11: return BindChest(_byCoords.TryGetValue(new Point(a, b), out Chest c) ? c : null, args);
			case 12: { Item it = _chest.item[a]; if (it == null) return -1; args[0] = it.stack; args[1] = it.maxStack; args[2] = it.prefix; return it.type; }
			case 13: _chest.item[a].stack = b; return 0;
			case 14: _chest.item[a].TurnToAir(); return 0;
			case 15: _chest.item[a].SetDefaults(b); return 0;
			case 16:
				Chest.RemoveChest(a);
				if (Main.player[Main.myPlayer].chest == a) Main.player[Main.myPlayer].chest = -1;
				return 0;
			case 17: return Main.netMode;
			case 18: NetMessage.SendData(a, -1, -1, null, b, args[0], args[1], args[2]); return 0;
			case 19: return TileObject.CanPlace(a, b, (ushort)args[0], args[1], 1, out _object) ? 1 : 0;
			case 20: { TileObject o = _object; TileObject.Place(o); args[0] = o.xCoord; args[1] = o.yCoord; return 0; }
			case 21: { Point16 p = new Point16(a, b); TileObjectData.OriginToTopLeft(args[0], args[1], ref p); args[0] = p.X; args[1] = p.Y; return 0; }
			case 22: return NPC.downedPlantBoss ? 1 : 0;
			case 23: AchievementsHelper.NotifyProgressionEvent(a); return 0;
			case 24: SoundEngine.PlaySound(22, a, b); return 0;
			case 25: Dust.NewDust(new Vector2(a, b), 16, 16, args[0]); return 0;
			case 26: return Main.player[a].chest;
			case 27: Item.NewItem(center: new Vector2(a, b), source: new EntitySource_OverfullChest(_chest.x, _chest.y, _chest), type: 5356); return 0;
			case 28: return _checkMech(a, b, 60) ? 1 : 0;
			case 29: return Chest.IsLocked(a, b) ? 1 : 0;
			case 30: return Chest.FindChest(a, b);
			case 31: return Chest.UsingChest(a);
			case 32: args[0] = Main.hardMode ? 1 : 0; return ItemID.Sets.ExtractinatorMode[a];
			case 33: Item.NewItem(new EntitySource_Wiring(a, b), a * 16, b * 16, 32, 32, args[0], args[1], noBroadcast: false, -1); return 0;
			case 34:
			{
				// In single player every item is reserved for the player; the linked host (netMode 2) leaves the ones out of reach to 255.
				WorldItem w = _item = Main.item[a];
				Rectangle r = w.Hitbox;
				args[0] = r.X; args[1] = r.Y; args[2] = r.Width; args[3] = r.Height;
				args[4] = (w.active ? 1 : 0) | (w.playerIndexTheItemIsReservedFor == Main.myPlayer || (LinkedLocal.Active && w.playerIndexTheItemIsReservedFor == 255) ? 2 : 0) | (ItemID.Sets.ItemsThatShouldNotBeInInventory[w.type] ? 4 : 0) | (w.IsACoin ? 8 : 0);
				args[5] = w.stack; args[6] = w.inner.prefix; args[7] = w.value;
				return w.type;
			}
			case 35: _item.stack = a; return 0;
			case 36: _item.TurnToAir(); return 0;
			case 37: { Item it = _item.inner.Clone(); it.newAndShiny = false; _chest.item[a] = it; return 0; }
			case 38: SoundEngine.PlaySound(7); return 0;
			case 39: return ContentSamples.ItemsByType[a].maxStack;
			case 40: _item.SyncItem(); Chest.VisualizeChestTransfer(_item.Center, new Vector2(a, b), args[0], Chest.ItemTransferVisualizationSettings.Hopper); return 0;
			case 41: ItemSorting.SortInventory(_chest, withSync: false, withFeedback: false); return 0;
			case 42:
			{
				long s = BitConverter.DoubleToInt64Bits(Main.worldSurface);
				args[0] = Main.maxTilesX; args[1] = Main.maxTilesY; args[2] = (int)s; args[3] = (int)(s >> 32);
				args[4] = NPC.sWidth; args[5] = NPC.sHeight; args[6] = NPC.safeRangeX; args[7] = NPC.safeRangeY;
				return 0;
			}
			case 43: Wiring.HitSwitch(a, b); return 0;
			case 44: return ((int[])_trackType.GetValue(null))[a];
			case 45: { Tile t = Main.tile[a, b]; t.frameX = (short)args[0]; t.frameY = (short)args[1]; return 0; }
			case 46: Minecart.FrameTrack(a, b, pound: true, mute: true); return 0;
			case 47: NetMessage.SendTileSquare(-1, a, b); return 0;
			case 48: return Main.eclipse || !Main.dayTime || (Main.invasionType > 0 && Main.invasionDelay == 0 && Main.invasionSize > 0) ? 1 : 0;
			case 49: Chest.SetupTravelShop(); NetMessage.SendTravelShop(-1); return 0;
			case 50: { NPC n = Main.npc[a]; if (!n.active) return 0; args[0] = (n.townNPC ? 1 : 0) | (n.homeless ? 2 : 0); args[1] = n.homeTileX; args[2] = n.homeTileY; return n.type; }
			case 51: { bool has = WorldGen.TownManager.HasRoom(a, out Point p); args[0] = p.X; args[1] = p.Y; return has ? 1 : 0; }
			case 52: return Main.rand.Next(a, b);
			case 53: return Main.rand.Next(a);
			case 54: WorldGen.bestX = a; WorldGen.bestY = b; return 0;
			case 55:
				for (int y = b; y < args[0]; y++)
				{
					Tile t = Main.tile[a, y];
					if (t.nactive() && Main.tileSolid[t.type]) return y;
				}
				return -1;
			case 56: return Collision.SolidTiles(a, b, args[0], args[1]) ? 1 : 0;
			case 57: { Player p = Main.player[a]; args[0] = (int)p.position.X; args[1] = (int)p.position.Y; args[2] = p.width; args[3] = p.height; return p.active ? 1 : 0; }
			case 58:
			{
				NPC n = Main.npc[NPC.NewNPC(NPC.GetSpawnSourceForTownSpawn(), a * 16, b * 16, 368, 1)];
				n.homeTileX = args[0]; n.homeTileY = args[1];
				n.homeless = true;
				if (args[2] != 0) n.direction = args[2];
				n.netUpdate = true;
				ChatHelper.BroadcastChatMessage(NetworkText.FromKey("Announcement.HasArrived", n.GetFullNetName()), ChatColors.NPCTravel);
				return 0;
			}
			case 59: return Main.maxNPCs;
			default: throw new InvalidOperationException("unknown chest use op " + op);
			}
		}
		catch (Exception e)
		{
			_pending = e;
			args[9] = THREW;
			return THREW;
		}
	}

	/// Runs a native entry; the result (0 for a method without one).
	internal static int Run(int entry, int a = 0, int b = 0, int c = 0, int d = 0, int e = 0, int f = 0, int g = 0)
	{
		// Placing a chest calls back into its placement hook, so the bound objects are kept per call.
		Chest chest = _chest; WorldItem item = _item; Exception pending = _pending;
		int* v = stackalloc int[8] { a, b, c, d, e, f, g, 0 };
		int result = 0, status;
		Exception thrown;
		_pending = null;
		try
		{
			status = trs_chest_use(entry, v, &result, _opPtr);
			thrown = _pending;
		}
		finally
		{
			_chest = chest; _item = item; _pending = pending;
		}
		Calls[entry]++;
		if (status == 0) return result;
		if (status == 2 && thrown != null) ExceptionDispatchInfo.Capture(thrown).Throw();
		Console.WriteLine("[CHEST-USE] native call " + entry + " failed (status " + status + "); stays managed from now on");
		_ready = 0;
		return result;
	}

	internal static void GasTrap(int index, Chest chest, int trap, int dx, int dy)
	{
		Chest saved = _chest;
		_chest = chest;
		try { Run(15, index, trap, dx, dy); }
		finally { _chest = saved; }
	}

	/// `ExtractinatorHelper.RollExtractinatorDrop` (the wired one rolls inside its own entry).
	internal static void RollDrop(int mode, int block, out int itemType, out int stack)
	{
		int r = Run(17, mode, block, Main.hardMode ? 1 : 0);
		itemType = (r >> 12) - 1;
		stack = r & 4095;
	}

	/// `Chest.DestroyChestDirect` swallows every exception.
	internal static void DestroyDirect(int x, int y, int id)
	{
		try { Run(13, x, y, id); }
		catch { }
	}

	internal static void TrackSwitch(Vector2 position, int width, int height, Minecart.Customization s) =>
		Run(19, Bits(position.X), Bits(position.Y), width, height, Bits(s.MinecartTextureWidth), Bits(s.MagnetOffset.X), Bits(s.MagnetOffset.Y));

	internal static string Report()
	{
		var sb = new System.Text.StringBuilder("[CHEST-USE] calls");
		for (int i = 1; i < Entries; i++) if (Calls[i] != 0) sb.Append(' ').Append(i).Append(':').Append(Calls[i]);
		return sb.ToString();
	}
}
