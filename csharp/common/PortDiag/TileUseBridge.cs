using System;
using System.Reflection;
using System.Runtime.ExceptionServices;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.Chat;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.Events;
using Terraria.GameContent.Tile_Entities;
using Terraria.GameContent.UI;
using Terraria.ID;
using Terraria.Localization;
using Terraria.Map;

namespace Terraria.PortDiag;

// Plan 72, 10b-12a: `Player.TileInteractionsUse` (the right click on a tile) runs natively (`terraria_rs` `tile_use`; op codes in its `op`). The
// rewriter mode `tile-use-native` hooks the method under `Live`. A host exception stops the native side at once and is rethrown as it was. On the
// linked host (netMode 2) the local player counts as netMode 0, so a sign opens instead of being asked from a server.
internal static unsafe class TileUseBridge
{
	[UnmanagedFunctionPointer(CallingConvention.Cdecl)]
	private delegate int HostOp(int op, int a, int b, int* args);

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_tile_use(int x, int y, IntPtr host);

	private const int THREW = int.MinValue;
	private static int _ready = -1;
	private static HostOp _op;
	private static IntPtr _opPtr;
	private static Player _p;
	private static Exception _pending;
	private static MethodInfo _filter, _station, _openChest, _hook;
	internal static long Calls, Used; // Used: clicks that did something

	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				_filter = typeof(Player).GetMethod("GetCraftingFilterForTile", BindingFlags.Static | BindingFlags.NonPublic);
				_station = typeof(Player).GetMethod("InteractWithCraftingStation", BindingFlags.Static | BindingFlags.NonPublic);
				_openChest = typeof(Player).GetMethod("OpenChest", BindingFlags.Instance | BindingFlags.NonPublic);
				_hook = typeof(Player).GetMethod("LaunchMinecartHook", BindingFlags.Instance | BindingFlags.NonPublic);
				if (_filter == null || _station == null || _openChest == null || _hook == null) throw new MissingMemberException("Player's private tile methods");
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				if (trs_tile_use(0, 0, IntPtr.Zero) != 1) throw new InvalidOperationException("tile_use entry check");
				_ready = 1;
				Console.WriteLine("[TILE-USE] TileInteractionsUse runs natively");
				return true;
			}
			catch (Exception e)
			{
				Console.WriteLine("[TILE-USE] native tile interactions unavailable, stay managed: " + e.Message);
				return false;
			}
		}
	}

	private static float F(int bits) => *(float*)&bits;
	private static int Bits(float f) => *(int*)&f;

	private static LegacySoundStyle ItemSound(int n) => n switch
	{
		2 => SoundID.Item2,
		4 => SoundID.Item4,
		11 => SoundID.Item11,
		37 => SoundID.Item37,
		149 => SoundID.Item149,
		179 => SoundID.Item179,
		_ => throw new InvalidOperationException("no item sound " + n),
	};

	private static int Op(int op, int a, int b, int* args)
	{
		try
		{
			Player p = _p;
			switch (op)
			{
			case 1:
				args[0] = WiresUI.Open || p.ownedProjectileCounts[651] > 0 ? 1 : 0;
				args[1] = p.releaseUseTile ? 1 : 0;
				args[2] = p.tileInteractAttempted ? 1 : 0;
				args[3] = p.snowBallLauncherInteractionCooldown;
				return 0;
			case 2:
			{
				Tile t = Main.tile[a, b];
				args[0] = t.frameX; args[1] = t.frameY; args[2] = t.active() ? 1 : 0;
				args[3] = TileID.Sets.Campfires[t.type] ? 1 : 0; args[4] = TileID.Sets.Torches[t.type] ? 1 : 0;
				args[5] = Main.tileSign[t.type] ? 1 : 0; args[6] = TileID.Sets.BasicChest[t.type] ? 1 : 0;
				return t.type;
			}
			case 3: { Tile t = Framing.GetTileSafely(a, b); args[0] = t.frameX; args[1] = t.frameY; return t.type; }
			case 4:
			{
				Tile t = Main.tile[a, b];
				if (args[0] != 0) t.frameX = (short)(t.frameX + args[0]);
				if (args[1] != 0) t.frameY = (short)(t.frameY + args[1]);
				return 0;
			}
			case 5: p.snowBallLauncherInteractionCooldown = a; return 0;
			case 6: return Main.rand.Next(a, b);
			case 7: return Main.rand.Next(a);
			case 8: SoundEngine.PlaySound(ItemSound(a), p.position); return 0;
			case 9: SoundEngine.PlaySound(28, a, b, 0); return 0;
			case 10:
			{
				int n = Projectile.NewProjectile(p.GetProjectileSource_TileInteraction(args[0], args[1]), F(args[2]), F(args[3]), F(args[4]), F(args[5]), a, args[6], F(args[7]), (b & 1) != 0 ? Main.myPlayer : p.whoAmI, F(args[8]), F(args[9]));
				if ((b & 2) != 0) Main.projectile[n].originatedFromActivableTile = true;
				return n;
			}
			case 11: Wiring.HitSwitch(a, b); return 0;
			case 12: NetMessage.SendData(a, -1, -1, null, b, F(args[0]), F(args[1]), F(args[2])); return 0;
			case 13:
				if (args[0] > 0) NetMessage.SendTileSquare(-1, a, b, args[0], args[1]);
				else NetMessage.SendTileSquare(-1, a, b);
				return 0;
			case 14: p.TryOpeningFullscreenMap(); return 0;
			case 15: Main.MapPylonTile = new Point16(a, b); return Main.PylonSystem.Pylons.Count;
			case 16:
			{
				TeleportPylonInfo info = Main.PylonSystem.Pylons[a];
				args[0] = info.PositionInTiles.X; args[1] = info.PositionInTiles.Y;
				return TeleportPylonsMapLayer.IsRevealed(info) ? 1 : 0;
			}
			case 17:
				Main.PanTargetMapFullscreen = false;
				Main.resetMapFull = false;
				Main.mapFullscreenPos.X = a;
				Main.mapFullscreenPos.Y = b;
				args[0] = Main.screenWidth; args[1] = Main.screenHeight; args[2] = Bits(Main.mapFullscreenScale);
				return 0;
			case 18: Main.mapFullscreenScale = F(args[0]); return 0;
			case 19:
				Animation.NewTemporaryAnimation(2, (ushort)args[0], a, b);
				NetMessage.SendTemporaryAnimation(-1, 2, args[0], a, b);
				return 0;
			case 20: WorldGen.SwitchMB(a, b); return 0;
			case 21: return WorldGen.ValidateTileSquareIsActiveAndOfType(a, b, args[0], args[1], (ushort)args[2]) ? 1 : 0;
			case 22: WorldGen.SwitchFountain(a, b); return 0;
			case 23: WorldGen.SwitchMonolith(a, b); return 0;
			case 24: p.GamepadEnableGrappleCooldown(); return 0;
			case 25: BirthdayParty.ToggleManualParty(); return 0;
			case 26: WorldGen.LaunchRocket(a, b, fromWiring: false); return 0;
			case 27: return WorldGen.ShiftTrapdoor(a, b, args[0] != 0) ? 1 : 0;
			case 28: return Bits(p.Center.Y);
			case 29: return WorldGen.ShiftTallGate(a, b, args[0] != 0) ? 1 : 0;
			case 30: return p.IsWithinSnappngRangeToTile(a, b, args[0]) ? 1 : 0;
			case 31: p.sitting.SitDown(p, a, b); return 0;
			case 32: WorldGen.LaunchRocketSmall(a, b, fromWiring: false); return 0;
			case 33: return ProjectileID.Sets.IsAGolfBall[Main.projectile[a].type] && Main.projectile[a].owner == p.whoAmI ? 1 : 0;
			case 34: Main.projectile[a].Kill(); return 0;
			case 35: { p.GetPreferredGolfBallToUse(out int projType); return projType; }
			case 36: { Projectile q = Main.projectile[args[0]]; return q.active && q.aiStyle == 73 && q.ai[0] == (float)a && q.ai[1] == (float)b ? 1 : 0; }
			case 37:
				if (args[0] != 0) WorldGen.KillTile(a, b, fail: true);
				else WorldGen.KillTile(a, b);
				return 0;
			case 38: return Main.netMode == 2 && !LinkedLocal.NetServer(p) ? 0 : Main.netMode;
			case 39: return DD2Event.Ongoing ? 1 : 0;
			case 40: DD2Event.RequestToSkipWaitTime(a, b); return 0;
			case 41: return !DD2Event.Ongoing && !NPC.AnyNPCs(548) && !Main.pumpkinMoon && !Main.snowMoon ? 1 : 0;
			case 42: return p.HasItemInInventoryOrOpenVoidBag(a) ? 1 : 0;
			case 43: return DD2Event.WouldFailSpawningHere(a, b) ? 1 : 0;
			case 44: DD2Event.FailureMessage(-1); return 0;
			case 45: return (b != 0 ? p.ConsumeItem(a, reverseOrder: true, includeVoidBag: true) : p.ConsumeItem(a)) ? 1 : 0;
			case 46: DD2Event.SummonCrystal(a, b, p.whoAmI); return 0;
			case 47: return p.UsingOrReusingItem ? 1 : 0;
			case 48: return p.ItemFitsWeaponRack(p.inventory[p.selectedItem]) ? 1 : 0;
			case 49: p.PlaceWeapon(a, b); return 0;
			case 50: return p.HasItem(a) && p.selectedItem != 58 ? 1 : 0;
			case 51: WorldGen.ToggleGemLock(a, b, args[0] != 0); return 0;
			case 52:
				switch (args[0])
				{
				case 395: TEItemFrame.OnPlayerInteraction(p, a, b); return 0;
				case 698: TEDeadCellsDisplayJar.OnPlayerInteraction(p, a, b); return 0;
				case 520: TEFoodPlatter.OnPlayerInteraction(p, a, b); return 0;
				case 471: TEWeaponsRack.OnPlayerInteraction(p, a, b); return 0;
				case 470: TEDisplayDoll.OnPlayerInteraction(p, a, b); return 0;
				case 475: TEHatRack.OnPlayerInteraction(p, a, b); return 0;
				default: throw new InvalidOperationException("no tile entity " + args[0]);
				}
			case 53: p.AddBuff(a, b); return 0;
			case 54:
				args[0] = (a == 0 ? Main.fastForwardTimeToDawn : Main.fastForwardTimeToDusk) ? 1 : 0;
				args[1] = a == 0 ? Main.sundialCooldown : Main.moondialCooldown;
				return 0;
			case 55: if (a == 0) Main.Sundialing(); else Main.Moondialing(); return 0;
			case 56: p.sleeping.StartSleeping(p, a, b); return 0;
			case 57: p.FindSpawn(); args[0] = p.SpawnX; args[1] = p.SpawnY; return 0;
			case 58: p.RemoveSpawn(); Main.NewText(Language.GetTextValue("Game.SpawnPointRemoved"), ChatColors.ServerMessage); return 0;
			case 59: return Player.CheckSpawn(a, b) ? 1 : 0;
			case 60: p.ChangeSpawn(a, b); Main.NewText(Language.GetTextValue("Game.SpawnPointSet"), ChatColors.ServerMessage); return 0;
			case 61:
			{
				object filter = _filter.Invoke(null, new object[] { a, b });
				if (filter == null) return 0;
				p.AdjTiles();
				_station.Invoke(null, new[] { filter });
				return 1;
			}
			case 62: p.tileInteractionHappened = true; Used++; return 0;
			case 63:
				args[0] = p.sign; args[1] = p.chest; args[2] = p.chestX; args[3] = p.chestY; args[4] = p.editedChestName ? 1 : 0;
				args[5] = Main.editChest ? 1 : 0; args[6] = p.direction; args[7] = p.disableVoidBag < 0 ? 1 : 0; args[8] = p.whoAmI; args[9] = p.gravDir == 1f ? 1 : 0;
				return 0;
			case 64: return args[0] != 0 ? Sign.ReadSign(a, b) : Sign.ReadSign(a, b, CreateIfMissing: false);
			case 65: p.CloseSign(); return 0;
			case 66: p.OpenSign(a); return 0;
			case 67: { long t = BitConverter.DoubleToInt64Bits(Main.time); args[0] = (int)t; args[1] = (int)(t >> 32); return Main.dayTime ? 1 : 0; }
			case 68: Main.NewText(Language.GetTextValue("Game.Time", a + ":" + (b < 10 ? "0" : "") + b + " " + Language.GetTextValue(args[0] != 0 ? "GameUI.TimePastMorning" : "GameUI.TimeAtMorning")), ChatColors.ServerMessage); return 0;
			case 69: return !NPC.AnyNPCs(245) && Main.hardMode && NPC.downedPlantBoss ? 1 : 0;
			case 70: { Item it = (a == 0 ? p.inventory : p.bank4.item)[b]; args[0] = it.stack; return it.type; }
			case 71:
			{
				Item[] bag = a == 0 ? p.inventory : p.bank4.item;
				bag[b].stack--;
				if (bag[b].stack > 0) return 0;
				if (args[0] != 0) bag[b].SetDefaults(0);
				else bag[b] = new Item();
				return 0;
			}
			case 72: Main.mouseItem = p.inventory[58].Clone(); return 0;
			case 73: SoundEngine.PlaySound(a); return 0;
			case 74: SoundEngine.PlaySound(15, (int)p.position.X, (int)p.position.Y, 0); return 0;
			case 75: NPC.SpawnOnPlayer(p.whoAmI, a); return 0;
			case 76: return WorldGen.IsLockedDoor(a, b) ? 1 : 0;
			case 77: WorldGen.UnlockDoor(a, b); return 0;
			case 78: return WorldGen.OpenDoor(a, b, args[0]) ? 1 : 0;
			case 79: return WorldGen.CloseDoor(a, b) ? 1 : 0;
			case 80: return p.useVoidBag() ? 1 : 0;
			case 81: return p.bank4.maxItems;
			case 82: p.SetTalkNPC(-1); Main.npcChatCornerItem = 0; Main.npcChatText = ""; return 0;
			case 83: Main.editChest = false; Main.npcChatText = string.Empty; return 0;
			case 84:
				NetMessage.SendData(33, -1, -1, NetworkText.FromLiteral(Main.chest[p.chest].name), p.chest, 1f);
				p.editedChestName = false;
				return 0;
			case 85: Main.CancelClothesWindow(quiet: true); return 0;
			case 86: Main.mouseRightRelease = false; return 0;
			case 87: p.chest = a; return 0;
			case 88: Main.stackSplit = a; return 0;
			case 89: p.piggyBankProjTracker.Clear(); p.voidLensChest.Clear(); return 0;
			case 90: return Chest.FindChest(a, b);
			case 91: _openChest.Invoke(p, new object[] { a, b, args[0] }); return 0;
			case 92:
				Main.playerInventory = false;
				p.chest = -1;
				p.SetTalkNPC(-1);
				Main.npcChatCornerItem = 0;
				Main.npcChatText = "";
				Main.interactedDresserTopLeftX = a;
				Main.interactedDresserTopLeftY = b;
				Main.OpenClothesWindow();
				return 0;
			case 93: WorldGen.ShootFromCannon(a, b, args[0], args[1], 0, 0f, p.whoAmI, fromWire: false); return 0;
			case 94: return Chest.IsLocked(Main.tile[a, b]) ? 1 : 0;
			case 95: return Chest.Unlock(a, b) ? 1 : 0;
			case 96: return WorldGen.IsChestRigged(a, b) ? 1 : 0;
			case 97: p._framesLeftEligibleForDeadmansChestDeathAchievement = a; return 0;
			case 98: AchievementsHelper.HandleSpecialEvent(p, a); return 0;
			case 99: return !p.mount.Active ? 0 : p.mount.Cart ? 3 : 1;
			case 100: p.mount.TryDismount(p); return 0;
			case 101: _hook.Invoke(p, new object[] { a, b }); return 0;
			default: throw new InvalidOperationException("unknown tile use op " + op);
			}
		}
		catch (Exception e)
		{
			_pending = e is TargetInvocationException && e.InnerException != null ? e.InnerException : e;
			args[9] = THREW;
			return THREW;
		}
	}

	/// Runs the interaction (always true: the managed body is not needed).
	public static bool Use(Player p, int x, int y)
	{
		Player sp = _p; Exception se = _pending;
		_p = p; _pending = null;
		int status;
		Exception e;
		try
		{
			status = trs_tile_use(x, y, _opPtr);
			e = _pending;
		}
		finally
		{
			_p = sp; _pending = se;
		}
		Calls++;
		if (status == 0) return true;
		if (status == 2 && e != null) { ExceptionDispatchInfo.Capture(e).Throw(); }
		Console.WriteLine("[TILE-USE] native call failed (status " + status + "); stays managed from now on");
		_ready = 0;
		// A panic can come after effects: running the managed body too would do them twice.
		return true;
	}
}
