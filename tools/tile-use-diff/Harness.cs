// Plan 72, 10b-12a: differential harness for the native `Player.TileInteractionsUse`. tools/tile-use-diff.sh pastes the pristine method into stubs, with the rewriter's hook guarded by H.Native; the real TileUseBridge.cs is compiled in against
// the game's Mono BCL and FNA.dll, and it runs on the game's Mono. Every case builds a random small world and player, runs the managed and the native
// path on two identical copies and compares the trace of effects (switches, sends, sounds, spawns, random draws, item use), the thrown exception, the
// player's fields, the map state and every tile. Queries answer from a hash of their arguments and the case's salt.
using System;
using System.Collections.Generic;
using System.Reflection;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.Audio;
using Terraria.Chat;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.Events;
using Terraria.GameContent.Tile_Entities;
using Terraria.GameContent.UI;
using Terraria.GameContent.UI.States;
using Terraria.ID;
using Terraria.Localization;
using Terraria.Map;
using Terraria.PortDiag;

namespace Terraria.PortDiag { internal static class PortDiagEnv { public static readonly bool RustLive = true; } internal static class LinkedLocal { public static bool NetServer(Player p) { return Main.netMode == 2; } } }
namespace Terraria.Audio
{
	public class LegacySoundStyle { public int N; }
	public static class SoundEngine
	{
		public static void PlaySound(LegacySoundStyle s, Vector2 p) { H.T("item sound " + s.N + " " + H.V(p)); }
		public static void PlaySound(int t, int x = -1, int y = -1, int style = 1) { H.T("sound " + t + " " + x + "," + y + " " + style); }
	}
}
namespace Terraria.ID
{
	public static class SoundID
	{
		static LegacySoundStyle S(int n) { return new LegacySoundStyle { N = n }; }
		public static readonly LegacySoundStyle Item2 = S(2), Item4 = S(4), Item11 = S(11), Item37 = S(37), Item149 = S(149), Item179 = S(179);
	}
	public static class TileID { public static class Sets { public static bool[] Campfires = new bool[760], Torches = new bool[760], BasicChest = new bool[760]; } }
	public static class ProjectileID { public static class Sets { public static bool[] IsAGolfBall = new bool[1200]; } }
}
namespace Terraria.Chat { public static class ChatColors { public static Color ServerMessage; } }
namespace Terraria.GameContent.Achievements { public static class AchievementsHelper { public static void HandleSpecialEvent(Player p, int e) { H.T("achievement " + e); } } }
namespace Terraria.Localization { public static class Language { public static string GetTextValue(string k) { return k; } public static string GetTextValue(string k, object a) { return k + " " + a; } } public class NetworkText { string s; public static NetworkText FromLiteral(string t) { return new NetworkText { s = t }; } public override string ToString() { return s; } } }
namespace Terraria.DataStructures
{
	public interface IEntitySource { }
	public class Src : IEntitySource { public string Name; public override string ToString() { return Name; } }
	public struct Point16
	{
		public short X, Y; public Point16(int x, int y) { X = (short)x; Y = (short)y; }
		public static implicit operator Point(Point16 p) { return new Point(p.X, p.Y); }
	}
}
namespace Terraria.Map { public static class TeleportPylonsMapLayer { public static bool IsRevealed(TeleportPylonInfo i) { return H.Ask(3, "revealed", i.PositionInTiles.X, i.PositionInTiles.Y) != 0; } } }
namespace Terraria.GameContent
{
	public struct TeleportPylonInfo { public Point16 PositionInTiles; }
	public class PylonSys { public List<TeleportPylonInfo> Pylons = new List<TeleportPylonInfo>(); }
}
namespace Terraria.GameContent.UI { public static class WiresUI { public static bool Open; } }
namespace Terraria.GameContent.UI.States { public static class NewCraftingUI { public class RecipeFilter { public int N; } } }
namespace Terraria.GameContent.Events
{
	public static class BirthdayParty { public static void ToggleManualParty() { H.T("party"); } }
	public static class DD2Event
	{
		public static bool Ongoing;
		public static void RequestToSkipWaitTime(int x, int y) { H.T("dd2 skip " + x + "," + y); }
		public static bool WouldFailSpawningHere(int x, int y) { return H.Ask(3, "dd2fail", x, y) == 0; }
		public static void FailureMessage(int c) { H.T("dd2 failure " + c); }
		public static void SummonCrystal(int x, int y, int who) { H.T("dd2 summon " + x + "," + y + " " + who); }
	}
}
namespace Terraria.GameContent.Tile_Entities
{
	public static class TEItemFrame { public static void OnPlayerInteraction(Player p, int x, int y) { H.T("te 395 " + x + "," + y); if (H.Ask(9, "te", x, y) == 0) throw new InvalidOperationException(); } }
	public static class TEDeadCellsDisplayJar { public static void OnPlayerInteraction(Player p, int x, int y) { H.T("te 698 " + x + "," + y); } }
	public static class TEFoodPlatter { public static void OnPlayerInteraction(Player p, int x, int y) { H.T("te 520 " + x + "," + y); } }
	public static class TEWeaponsRack { public static void OnPlayerInteraction(Player p, int x, int y) { H.T("te 471 " + x + "," + y); } }
	public static class TEDisplayDoll { public static void OnPlayerInteraction(Player p, int x, int y) { H.T("te 470 " + x + "," + y); } }
	public static class TEHatRack { public static void OnPlayerInteraction(Player p, int x, int y) { H.T("te 475 " + x + "," + y); } }
}
namespace Terraria
{
	public static class Sign { public static int ReadSign(int x, int y, bool CreateIfMissing = true) { H.T("readsign " + x + "," + y + CreateIfMissing); return H.Ask(3, "sign", x, y) - 1; } }
	public class Tracker { public void Clear() { H.T("tracker"); } }
	public class Mount { public bool Active, Cart; public void TryDismount(Player p) { H.T("dismount"); Active = false; } }
	public class Chest
	{
		public string name = "box"; public int maxItems; public Item[] item;
		public static int FindChest(int x, int y) { int k = H.Ask(4, "chest", x, y); return k == 0 ? -1 : k == 1 ? 7 : k; }
		public static bool IsLocked(int x, int y) { return IsLocked(Main.tile[x, y]); }
#include_locked
		public static bool Unlock(int x, int y) { H.T("unlockchest " + x + "," + y); if (H.Ask(4, "unlock", x, y) == 0) return false; if (!IsLocked(x, y)) return false; Main.tile[x, y].frameX -= 36; return true; }
	}
	public static class H
	{
		public static bool Native; public static long Salt; public static List<string> Trace = new List<string>(); public static Dictionary<string, int> Seen = new Dictionary<string, int>();
		public static void T(string s) { Trace.Add(s); string k = s.Split(' ')[0]; int n; Seen.TryGetValue(k, out n); Seen[k] = n + 1; }
		public static string B(float f) { return BitConverter.ToInt32(BitConverter.GetBytes(f), 0).ToString(); }
		public static string V(Vector2 v) { return B(v.X) + "," + B(v.Y); }
		public static int Ask(int n, string what, params int[] v)
		{
			ulong h = (ulong)Salt * 0x9E3779B97F4A7C15UL + 1;
			foreach (char c in what) { h ^= c; h *= 0x100000001B3UL; }
			foreach (int i in v) { h ^= (uint)i; h *= 0x100000001B3UL; h ^= h >> 29; }
			h ^= h >> 31; h *= 0xBF58476D1CE4E5B9UL; h ^= h >> 27;
			return (int)(h % (ulong)n);
		}
	}
	public class Rng
	{
		ulong s; public Rng(ulong seed) { s = seed | 1; }
		public int Next(int n) { s ^= s << 13; s ^= s >> 7; s ^= s << 17; int r = (int)(s % (ulong)n); H.T("rand " + n + "=" + r); return r; }
		public int Next(int a, int b) { return a + Next(b - a); }
	}

	public static class Main
	{
		public static Rng rand; public static int myPlayer, netMode, screenWidth, screenHeight, sundialCooldown, moondialCooldown; public static Tile[,] tile;
		public static Projectile[] projectile; public static Point16 MapPylonTile; public static PylonSys PylonSystem; public static bool PanTargetMapFullscreen, resetMapFull;
		public static Vector2 mapFullscreenPos; public static float mapFullscreenScale; public static bool[] tileSign = new bool[760]; public static Chest[] chest = new Chest[8]; public static double time; public static bool dayTime, hardMode, editChest, mouseRightRelease, playerInventory; public static int stackSplit, npcChatCornerItem, interactedDresserTopLeftX, interactedDresserTopLeftY; public static string npcChatText; public static Item mouseItem;
		public static void OpenClothesWindow() { H.T("openclothes"); }
		public static void CancelClothesWindow(bool quiet = false) { H.T("cancelclothes " + quiet); }
		public static bool pumpkinMoon, snowMoon, fastForwardTimeToDawn, fastForwardTimeToDusk;
		public static void Sundialing() { H.T("sundial"); }
		public static void Moondialing() { H.T("moondial"); }
		public static void NewText(string s, Color c) { H.T("text " + s); }
	}
	public static class Utils
	{
		public static int ToInt(this bool v) { return v ? 1 : 0; }
#include_including
	}
	public class Tile { public ushort type; public short frameX, frameY; public bool act; public bool active() { return act; } }
	public static class Framing { public static Tile GetTileSafely(int x, int y) { return Main.tile[x, y]; } }
	public class Item { public int type, stack; public void SetDefaults(int t) { H.T("setdefaults " + t); type = t; stack = 0; } public Item Clone() { return (Item)MemberwiseClone(); } }
	public static class Animation { public static void NewTemporaryAnimation(int t, ushort tt, int x, int y) { H.T("anim " + t + " " + tt + " " + x + "," + y); } }
	public static class NetMessage
	{
		public static void SendData(int m, int r = -1, int i = -1, object text = null, int n = 0, float n2 = 0f, float n3 = 0f, float n4 = 0f, int n5 = 0) { H.T("send " + m + (text ?? "") + " " + n + " " + n2 + " " + n3 + " " + n4 + " " + n5); }
		public static void SendTemporaryAnimation(int w, int a, int t, int x, int y) { H.T("sendanim " + a + " " + t + " " + x + "," + y); }
		public static void SendTileSquare(int w, int x, int y, int sx, int sy) { H.T("square " + x + "," + y + " " + sx + "x" + sy); }
		public static void SendTileSquare(int w, int x, int y) { H.T("square " + x + "," + y); }
	}
	public static class Wiring { public static void HitSwitch(int x, int y) { H.T("switch " + x + "," + y); } }
	public static class WorldGen
	{
		public static void SwitchMB(int x, int y) { H.T("musicbox " + x + "," + y); }
		public static void SwitchFountain(int x, int y) { H.T("fountain " + x + "," + y); }
		public static void SwitchMonolith(int x, int y) { H.T("monolith " + x + "," + y); }
		public static void LaunchRocket(int x, int y, bool fromWiring) { H.T("rocket " + x + "," + y + fromWiring); }
		public static void LaunchRocketSmall(int x, int y, bool fromWiring) { H.T("smallrocket " + x + "," + y + fromWiring); }
		public static bool ShiftTrapdoor(int x, int y, bool above) { H.T("trapdoor " + x + "," + y + above); Program.P.position.Y += H.Ask(3, "shove", x) * 24 - 24; return H.Ask(3, "trap", x, y, above ? 1 : 0) == 0; }
		public static bool ShiftTallGate(int x, int y, bool closing) { H.T("gate " + x + "," + y + closing); return H.Ask(2, "gate", x, y) == 0; }
		public static void KillTile(int x, int y, bool fail = false) { H.T("killtile " + x + "," + y + fail); if (!fail) { Main.tile[x, y].act = false; Main.tile[x, y].type = 0; } }
		public static void ToggleGemLock(int x, int y, bool on) { H.T("gemlock " + x + "," + y + on); }
#include_validate
		public static bool IsLockedDoor(int x, int y) { return H.Ask(2, "doorlock", x, y) == 0; }
		public static void UnlockDoor(int x, int y) { H.T("unlockdoor " + x + "," + y); }
		public static bool OpenDoor(int x, int y, int d) { H.T("opendoor " + x + "," + y + " " + d); if (H.Ask(3, "open", x, y, d) == 0) return false; Main.tile[x, y].type = 11; return true; }
		public static bool CloseDoor(int x, int y, bool forced = false) { H.T("closedoor " + x + "," + y); return H.Ask(2, "close", x, y) == 0; }
		public static void ShootFromCannon(int x, int y, int angle, int ammo, int dmg, float kb, int owner, bool fromWire) { H.T("cannon " + x + "," + y + " " + angle + " " + ammo + " " + dmg + " " + kb + " " + owner + fromWire); }
		public static bool IsChestRigged(int x, int y) { return Main.tile[x, y].type == 467 && H.Ask(2, "rigged", x) == 0; }
		public static bool InWorld(int x, int y, int fluff = 0) { return x >= fluff && y >= fluff && x < Main.tile.GetLength(0) - fluff && y < Main.tile.GetLength(1) - fluff; }
	}
	public static class NPC { public static bool downedPlantBoss; public static void SpawnOnPlayer(int p, int t) { H.T("boss " + p + " " + t); } public static bool AnyNPCs(int t) { return H.Ask(4, "npcs", t) == 0; } }
	public class Projectile
	{
		public bool active, originatedFromActivableTile; public int type, owner, aiStyle, idx; public float[] ai = new float[3];
		public void Kill() { H.T("kill " + idx); active = false; }
		public static int NewProjectile(IEntitySource s, float X, float Y, float SX, float SY, int Type, int Damage, float KB, int Owner = -1, float a0 = 0f, float a1 = 0f, float a2 = 0f)
		{
			H.T("projectile " + s + " " + H.B(X) + "," + H.B(Y) + " " + H.B(SX) + "," + H.B(SY) + " " + Type + " " + Damage + " " + H.B(KB) + " " + Owner + " " + a0 + " " + a1 + " " + a2);
			int n = Type % 1000; Main.projectile[n] = new Projectile { idx = n, active = true, type = Type, owner = Owner }; return n;
		}
	}
	public class Seat { public void SitDown(Player p, int x, int y) { H.T("sit " + x + "," + y); } public void StartSleeping(Player p, int x, int y) { H.T("sleep " + x + "," + y); } }
	public partial class Player
	{
		public int[] ownedProjectileCounts = new int[1100]; public bool releaseUseTile, tileInteractAttempted, tileInteractionHappened, usingItem;
		public int snowBallLauncherInteractionCooldown, whoAmI, selectedItem, SpawnX, SpawnY, direction; public float gravDir; public Vector2 position; public Item[] inventory = new Item[59];
		public int sign, chest, chestX, chestY, disableVoidBag, _framesLeftEligibleForDeadmansChestDeathAchievement; public bool editedChestName; public Chest bank4 = new Chest(); public Mount mount = new Mount(); public Tracker piggyBankProjTracker = new Tracker(), voidLensChest = new Tracker();
		public bool useVoidBag() { return H.Ask(3, "voidbag") != 0; }
		public void SetTalkNPC(int n) { H.T("talk " + n); }
		public void CloseSign(bool quiet = false) { H.T("closesign " + quiet); sign = -1; }
		public void OpenSign(int s) { H.T("opensign " + s); sign = s; }
		private void OpenChest(int x, int y, int n) { H.T("openchest " + x + "," + y + " " + n); chest = n; chestX = x; chestY = y; }
		private void LaunchMinecartHook(int x, int y) { H.T("trackhook " + x + "," + y); }
		public Seat sitting = new Seat(), sleeping = new Seat();
		public Vector2 Center { get { return new Vector2(position.X + 10f, position.Y + 21f); } }
		public bool UsingOrReusingItem { get { return usingItem; } }
		public void TryOpeningFullscreenMap() { H.T("openmap"); }
		public void GamepadEnableGrappleCooldown() { H.T("grapplecooldown"); }
		public bool IsWithinSnappngRangeToTile(int x, int y, int d) { return H.Ask(4, "snap", x, y, d) != 0; }
		public void GetPreferredGolfBallToUse(out int t) { H.T("golfball"); t = 721 + H.Ask(5, "golf"); }
		public IEntitySource GetProjectileSource_TileInteraction(int x, int y) { return new Src { Name = "tile " + x + "," + y }; }
		public bool ItemFitsWeaponRack(Item i) { return i.type % 3 == 0; }
		public void PlaceWeapon(int x, int y) { H.T("placeweapon " + x + "," + y); }
		public bool HasItem(int t) { return H.Ask(3, "has", t) != 0; }
		public bool HasItemInInventoryOrOpenVoidBag(int t) { return H.Ask(4, "hasvoid", t) != 0; }
		public bool ConsumeItem(int t, bool reverseOrder = false, bool includeVoidBag = false) { H.T("consume " + t + reverseOrder + includeVoidBag); return H.Ask(4, "consume", t) != 0; }
		public void AddBuff(int t, int time) { H.T("buff " + t + " " + time); }
		public void FindSpawn() { H.T("findspawn"); if (H.Ask(2, "spawn") == 0) { SpawnX = Program.Bx; SpawnY = Program.By; } }
		public void RemoveSpawn() { H.T("removespawn"); SpawnX = SpawnY = -1; }
		public static bool CheckSpawn(int x, int y) { return H.Ask(3, "check", x, y) != 0; }
		public void ChangeSpawn(int x, int y) { H.T("changespawn " + x + "," + y); SpawnX = x; SpawnY = y; }
		public void AdjTiles() { H.T("adjtiles"); }
		private static void InteractWithCraftingStation(NewCraftingUI.RecipeFilter f) { H.T("station " + f.N); }
		private static NewCraftingUI.RecipeFilter GetCraftingFilterForTile(int x, int y) { int t = Main.tile[x, y].type; return H.Ask(3, "filter", t) == 0 ? new NewCraftingUI.RecipeFilter { N = t } : null; }
#include_player
	}
	public static class Program
	{
		public static Player P; public static int Bx, By; const int W = 24, HT = 24;
		static ulong _s = 88172645463325252UL;
		static ulong R() { _s ^= _s << 13; _s ^= _s >> 7; _s ^= _s << 17; return _s; }
		static int N(int n) { return (int)((R() >> 7) % (ulong)n); }
		// Every tile the a1 branches name, then a2 and plain ones.
		static readonly int[] Types = { 212, 132, 136, 144, 597, 441, 468, 139, 215, 207, 410, 480, 509, 657, 658, 720, 721, 725, 733, 455, 216, 386, 387, 388, 389, 15, 497, 89, 102, 487, 335, 411, 494, 338, 33, 49, 372, 174, 646, 4, 50, 466, 334, 440, 395, 698, 520, 471, 470, 475, 125, 621, 464, 699, 377, 354, 287, 356, 663, 79, 55, 21, 10, 11, 104, 1, 18, 55, 85, 237, 88, 209, 510, 511, 467, 29, 97, 463, 491, 314 };
		static readonly int[] Heavy = { 212, 597, 215, 386, 387, 338, 466, 334, 440, 79, 494, 441, 50, 10, 21, 21, 467, 88, 209, 237, 510, 491, 463, 104, 55 };
		static int X, Y;
		static void Make(ulong seed)
		{
			ulong keep = _s; _s = seed | 1; for (int i = 0; i < 4; i++) R();
			H.Salt = (long)(seed >> 3); H.Trace.Clear();
			for (int i = 0; i < 760; i++) { TileID.Sets.Campfires[i] = i == 215; TileID.Sets.Torches[i] = i == 4; TileID.Sets.BasicChest[i] = i == 21 || i == 467; Main.tileSign[i] = i == 55 || i == 85; }
			for (int i = 0; i < 1200; i++) ProjectileID.Sets.IsAGolfBall[i] = i >= 721 && i < 726;
			Main.rand = new Rng(seed * 31); Main.netMode = N(3); Main.myPlayer = N(3); Main.screenWidth = 800 + N(1800); Main.screenHeight = 600 + N(900);
			Main.sundialCooldown = N(2) * 3; Main.moondialCooldown = N(2) * 3; Main.fastForwardTimeToDawn = N(3) == 0; Main.fastForwardTimeToDusk = N(3) == 0;
			Main.pumpkinMoon = N(6) == 0; Main.snowMoon = N(6) == 0; DD2Event.Ongoing = N(4) == 0; WiresUI.Open = N(40) == 0;
			Main.MapPylonTile = new Point16(-1, -1); Main.PanTargetMapFullscreen = Main.resetMapFull = true; Main.mapFullscreenPos = new Vector2(-1f, -1f); Main.mapFullscreenScale = 0.1f + N(1600) / 40f;
			Main.PylonSystem = new PylonSys(); int np = N(6); for (int i = 0; i < np; i++) Main.PylonSystem.Pylons.Add(new TeleportPylonInfo { PositionInTiles = new Point16(N(N(2) == 0 ? 40 : 8400), N(N(2) == 0 ? 40 : 2400)) });
			int type = N(2) == 0 ? Heavy[N(Heavy.Length)] : Types[N(Types.Length)]; X = 6 + N(12); Y = 6 + N(12);
			Main.tile = new Tile[W, HT];
			for (int x = 0; x < W; x++) for (int y = 0; y < HT; y++) Main.tile[x, y] = new Tile { act = true, type = (ushort)type, frameX = (short)(N(9) * 18), frameY = (short)(N(9) * 18) };
			Tile c = Main.tile[X, Y];
			if (type == 215) { int ox = N(3), oy = N(2), fx = N(5) * 54, fy = N(2) * 36; for (int x = 0; x < 3; x++) for (int y = 0; y < 2; y++) { Tile q = Main.tile[X - ox + x, Y - oy + y]; q.frameX = (short)(fx + x * 18); q.frameY = (short)(fy + y * 18); } if (N(5) == 0) Main.tile[X - ox + N(3), Y - oy + N(2)].type = 1; }
			if (type == 334) { c.frameY = (short)(N(3) * 18); for (int x = X - 2; x <= X; x++) for (int y = Y - 1; y <= Y + 1; y++) if (N(3) != 0) Main.tile[x, y].frameX = (short)(N(2) == 0 ? 5000 * (1 + N(5)) + N(300) : N(6) * 18); }
			if (type == 440) { c.frameX = (short)(N(8) * 54 + N(3) * 18); c.frameY = (short)(N(3) * 54 + N(3) * 18); }
			if (type == 50 && N(2) == 0) c.frameX = 90;
			if (type == 466) c.frameY = (short)(N(4) * 18);
			if (type == 338) c.frameY = (short)(N(2) * 18);
			if (type == 411) c.frameX = (short)(N(4) * 18);
			if (type == 79) { c.frameX = (short)(N(8) * 18); c.frameY = (short)(N(10) * 18); }
			if (N(3) == 0 && type != 215 && type != 79) { c.frameX = (short)(N(40) * 18); }
			// the bed's own spawn point, worked out apart from both bodies: one of its candidates
			Bx = X - c.frameX / 18 + (c.frameX >= 72 ? 5 : 2); By = Y - c.frameY / 18 % 2 + 2;
			Main.projectile = new Projectile[1000];
			for (int i = 0; i < 1000; i++) Main.projectile[i] = new Projectile { idx = i, active = N(2) == 0, type = N(300) == 0 ? 721 + N(5) : N(700), owner = N(3), aiStyle = 1 };
			if (N(2) == 0) { Projectile q = Main.projectile[N(1000)]; q.active = N(4) != 0; q.aiStyle = N(5) == 0 ? 72 : 73; q.ai[0] = X; q.ai[1] = Y - N(2); }
			var p = P = new Player(); p.whoAmI = N(3); p.position = new Vector2(N(400) + N(8) / 8f, Y * 16 - 60 + N(80)); if (N(6) == 0) p.position.Y = Y * 16 - 21;
			p.ownedProjectileCounts[651] = N(40) == 0 ? 1 : 0; p.releaseUseTile = N(12) != 0; p.tileInteractAttempted = N(20) != 0; p.snowBallLauncherInteractionCooldown = N(3) - 1; p.usingItem = N(4) == 0;
			p.selectedItem = N(5) == 0 ? 58 : N(10); p.gravDir = 1f; p.direction = 1; p.SpawnX = p.SpawnY = -1;
			for (int i = 0; i < 59; i++) p.inventory[i] = new Item { type = N(9) };
			// the second half: locked styles, keys, cells, the open container, the sign, the clock
			if (type == 21) { int style = new[] { 0, 1, 2, 4, 23, 24, 25, 26, 27, 36, 38, 40 }[N(12)]; for (int x = X - 1; x <= X; x++) for (int y = Y - 1; y <= Y; y++) Main.tile[x, y].frameX = (short)(style * 36 + N(2) * 18); c.frameY = (short)(N(2) * 18); if (N(4) != 0) { int k = c.frameX / 18 % 2; Main.tile[X - k, Y - c.frameY / 18].frameX = (short)(style * 36); } }
			if (type == 467) { for (int x = X - 1; x <= X; x++) for (int y = Y - 1; y <= Y; y++) Main.tile[x, y].frameX = (short)((N(2) == 0 ? 13 : N(3)) * 36 + N(2) * 18); c.frameY = (short)(N(2) * 18); }
			if (type == 463 || type == 491) { c.frameX = (short)(N(4) * 18); c.frameY = (short)(N(4) * 18); }
			if (type == 88) c.frameY = (short)(N(2) * 18);
			if (type == 209) { c.frameX = (short)(N(20) * 18); c.frameY = (short)(N(30) * 18); }
			if (type == 510 || type == 511) { c.frameX = (short)(N(4) * 18); c.frameY = (short)(N(16) * 18); }
			Main.time = N(3) == 0 ? N(54000) : N(540000) / 10.0; Main.dayTime = N(2) == 0; Main.hardMode = N(4) != 0; NPC.downedPlantBoss = N(4) != 0; Main.editChest = N(3) == 0; Main.mouseRightRelease = true; Main.playerInventory = N(2) == 0;
			Main.stackSplit = 0; Main.npcChatCornerItem = 5; Main.npcChatText = "hi"; Main.mouseItem = new Item(); Main.interactedDresserTopLeftX = Main.interactedDresserTopLeftY = 0;
			for (int i = 0; i < 8; i++) Main.chest[i] = new Chest { name = "box" + i };
			p.sign = N(4) - 1; p.chest = N(3) == 0 ? -1 : new[] { -2, -3, -4, -5, 2, 3, 7, 7 }[N(8)]; p.editedChestName = N(3) == 0; p.disableVoidBag = N(4) == 0 ? 3 : -1; p.gravDir = N(5) == 0 ? -1f : 1f; p.direction = N(2) * 2 - 1;
			p.chestX = X - N(2); p.chestY = Y - N(2); p.mount.Active = N(2) == 0; p.mount.Cart = N(2) == 0;
			int[] keys = { 327, 329, 1533, 1534, 1535, 1536, 1537, 4714, 1141, 1293 }; int dense = N(3) == 0 ? 2 : 12;
			for (int i = 0; i < 59; i++) { p.inventory[i].stack = 1 + N(3); if (N(dense) == 0) p.inventory[i] = new Item { type = keys[N(10)], stack = N(4) }; }
			p.bank4.maxItems = N(5) == 0 ? 40 : 6; p.bank4.item = new Item[40]; for (int i = 0; i < 40; i++) p.bank4.item[i] = new Item { type = N(3) == 0 ? keys[N(10)] : 0, stack = N(3) };
			_s = keep;
		}
		static string Run(ulong seed, bool native, out int type)
		{
			Make(seed); H.Native = native; type = Main.tile[X, Y].type; string ret = "";
			try { typeof(Player).GetMethod("TileInteractionsUse", BindingFlags.Instance | BindingFlags.NonPublic).Invoke(P, new object[] { X, Y }); }
			catch (Exception e) { while (e is TargetInvocationException && e.InnerException != null) e = e.InnerException; ret = "threw " + e.GetType().Name; }
			var sb = new StringBuilder("tile " + type + " " + ret + " | " + string.Join(", ", H.Trace.ToArray()) + " || ");
			sb.Append(P.tileInteractionHappened).Append(P.snowBallLauncherInteractionCooldown).Append(' ').Append(H.V(P.position)).Append(' ').Append(P.SpawnX).Append(',').Append(P.SpawnY);
			sb.Append(" map ").Append(Main.MapPylonTile.X).Append(',').Append(Main.MapPylonTile.Y).Append(Main.PanTargetMapFullscreen).Append(Main.resetMapFull).Append(H.V(Main.mapFullscreenPos)).Append(' ').Append(H.B(Main.mapFullscreenScale));
			sb.Append(" player ").Append(P.sign).Append(' ').Append(P.chest).Append(' ').Append(P.chestX).Append(',').Append(P.chestY).Append(P.editedChestName).Append(P._framesLeftEligibleForDeadmansChestDeathAchievement);
			sb.Append(" main ").Append(Main.editChest).Append(Main.mouseRightRelease).Append(Main.playerInventory).Append(Main.stackSplit).Append(' ').Append(Main.npcChatCornerItem).Append(Main.npcChatText).Append(' ').Append(Main.interactedDresserTopLeftX).Append(',').Append(Main.interactedDresserTopLeftY).Append(" mouse ").Append(Main.mouseItem.type).Append('x').Append(Main.mouseItem.stack);
			sb.Append(" items"); foreach (Item it in P.inventory) sb.Append(' ').Append(it.type).Append('x').Append(it.stack); foreach (Item it in P.bank4.item) sb.Append(' ').Append(it.type).Append('x').Append(it.stack);
			ulong h = 1469598103934665603UL;
			foreach (Tile t in Main.tile) h = (h ^ ((ulong)t.type | (t.act ? 1UL << 16 : 0) | (ulong)(ushort)t.frameX << 17 | (ulong)(ushort)t.frameY << 34)) * 1099511628211UL;
			sb.Append(" tiles ").Append(h);
			int o = 0; foreach (Projectile q in Main.projectile) if (q.originatedFromActivableTile) o = o * 31 + q.idx + 1;
			return sb.Append(" orig ").Append(o).ToString();
		}
		public static int Go(string[] args)
		{
			if (!TileUseBridge.Live) { Console.WriteLine("native path not live"); return 2; }
			int rounds = args.Length > 0 ? int.Parse(args[0]) : 60000; if (args.Length > 1) { _s ^= ulong.Parse(args[1]) * 0x9E3779B97F4A7C15UL; R(); }
			long bad = 0, threw = 0; var did = new SortedDictionary<int, int>();
			for (int i = 0; i < rounds; i++)
			{
				ulong seed = R(); int type; string a = Run(seed, false, out type), b = Run(seed, true, out type);
				if (a.Contains(" threw ")) threw++;
				if (a.Contains(" || True")) { int n; did.TryGetValue(type, out n); did[type] = n + 1; }
				if (a != b && bad++ < 6) Console.WriteLine("MISMATCH round " + i + "\n  managed " + a + "\n  native  " + b);
			}
			var sb = new StringBuilder("interactions by tile:"); foreach (var kv in did) sb.Append(" " + kv.Key + ":" + kv.Value); Console.WriteLine(sb);
			sb = new StringBuilder("effects:"); foreach (var kv in H.Seen) sb.Append(" " + kv.Key + ":" + kv.Value); Console.WriteLine(sb);
			Console.WriteLine("native calls " + TileUseBridge.Calls + ", managed throws " + threw);
			Console.WriteLine("DONE cases " + rounds + " mismatches " + bad);
			return bad == 0 ? 0 : 1;
		}
	}
	public static class EntryPoint { public static int Main(string[] a) { return Program.Go(a); } }
}
