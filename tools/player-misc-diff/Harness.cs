// Plan 72, 10b-9h2e: differential harness for the native small player, mount and chest methods. tools/player-misc-diff.sh pastes the pristine
// methods (Player.ChangeDir, RemoveAllGrapplingHooks, PlayerNoSpaceTeleport, QuickMinecart, QuickMinecartSnap; Collision.GetTilesIn;
// Framing.GetTileSafely; WorldGen.IsRope (both), GetRopeEnds, InWorld; Mount.CanMount, TryDismountWithResult; NPC.BigMimicSummonCheck;
// Projectile.GasTrapCheck) into stubs, with the rewriter's hooks guarded by H.Native; the real PlayerMiscBridge.cs and the generated
// PlayerVisualFields.g.cs are compiled in against the game's Mono BCL and FNA.dll, and it runs on the game's Mono. Every case builds a random
// world (tiles with null entries, chests, projectiles, mount data), runs the managed and the native path on two identical copies and compares the
// result, the thrown exception, the trace of managed calls, every player field and the whole world.
using System;
using System.Collections.Generic;
using System.Reflection;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.ID;
using Terraria.ObjectData;

namespace Terraria.PortDiag { internal static class PortDiagEnv { public static readonly bool RustLive = true; } }
namespace Terraria.ID
{
	public static class ItemID { public static class Sets { public static bool[] IsFood = new bool[6000]; } }
	public static class MountID { public static class Sets { public static bool[] Cart = new bool[60], CanUseHooks = new bool[60]; } }
	public static class TileID { public static class Sets { public static bool[] Platforms = new bool[700], BasicChest = new bool[700]; } }
	public static class ArmorIDs
	{
		public static class Back { public static readonly int Count = 50; public static class Sets { public static bool[] DrawInTailLayer = new bool[60], DrawInBackpackLayer = new bool[60]; } }
		public static class Legs { public static class Sets { public static bool[] IncompatibleWithFrogLeg = new bool[300]; } }
		public static class Shoe { public static class Sets { public static int[] MaleToFemaleID = new int[60]; } }
		public static class Face { public static class Sets { public static bool[] DrawInFaceHeadLayer = new bool[60], DrawInFaceMaskLayer = new bool[60], DrawInFaceFlowerLayer = new bool[60]; } }
		public static class Balloon { public static class Sets { public static bool[] DrawInFrontOfBackArmLayer = new bool[60]; } }
	}
}
namespace Terraria.DataStructures
{
	public interface IEntitySource { }
	public class Src : IEntitySource { public string Name; public override string ToString() { return Name; } }
	public class TileReachCheckSettings
	{
		public static readonly TileReachCheckSettings Simple = new TileReachCheckSettings();
		public void GetTileRegion(Player player, out int LX, out int LY, out int HX, out int HY, int TB = 0)
		{
			H.T("region");
			int x = (int)player.position.X / 16, y = (int)player.position.Y / 16;
			LX = x - player.reach; HX = x + player.reach + 1; LY = y - player.reach; HY = y + player.reach + 2;
		}
	}
}
namespace Terraria.GameContent
{
	public static class TeleportHelpers
	{
		public static bool FindClosestTeleportSpotNoSpace(Player player, out Vector2 resultPosition)
		{
			H.T("findspot");
			resultPosition = new Vector2(player.position.X + 37.5f, player.position.Y - 12.25f);
			return H.Hash(player.position.X, player.position.Y) % 3 != 0;
		}
	}
}
namespace Terraria.ObjectData
{
	public class TileObjectData
	{
		public int Width;
		public static bool CustomPlace(int type, int style) { H.T("customplace " + type); return type % 3 != 0; }
		public static TileObjectData GetTileData(int type, int style, int alternate = 0) { H.T("tiledata " + type); return type % 5 == 0 ? null : new TileObjectData { Width = type % 4 + 1 }; }
	}
}
namespace Terraria
{
	public static class H
	{
		public static bool Native; public static long Salt; public static List<string> Trace = new List<string>();
		public static void T(string s) { Trace.Add(s); }
		public static string B(float f) { return BitConverter.ToInt32(BitConverter.GetBytes(f), 0).ToString(); }
		public static int Hash(params float[] v)
		{
			ulong h = (ulong)Salt * 0x9E3779B97F4A7C15UL + 1;
			foreach (float f in v) { h ^= (uint)BitConverter.ToInt32(BitConverter.GetBytes(f), 0); h *= 0x100000001B3UL; h ^= h >> 29; }
			return (int)(h % 1000003);
		}
	}
	public class UnifiedRandom { public int Next(int max) { return 0; } }
	public class Dust { public Vector2 velocity; public bool noLight; }
	public static class Main
	{
		public static UnifiedRandom rand; public static Dust[] dust = new Dust[1];
		public static float cameraX; public static bool hardMode; public static int maxTilesX, maxTilesY, myPlayer, netMode;
		public static bool[] tileRope = new bool[700];
		public static Tile[,] tile; public static Chest[] chest; public static NPC[] npc; public static Projectile[] projectile;
	}
	public static class Utils
	{
		public static int Clamp(int value, int min, int max) { if (value > max) return max; if (value < min) return min; return value; }
		public static int ToInt(bool value) { return value ? 1 : 0; }
		public static Vector2 ToVector2(this Point p) { return new Vector2(p.X, p.Y); }
		public static Point ToTileCoordinates(this Vector2 vec) { return new Point((int)vec.X >> 4, (int)vec.Y >> 4); }
	}
	public class Tile
	{
		public ushort type; public short frameX, frameY; public bool act;
		public bool active() { return act; }
		public void ClearTile() { H.T("cleartile"); act = false; } // as vanilla: type and frames stay
	}
	public class Item
	{
		public int type, stack, stringColor, headSlot = -1, bodySlot = -1, legSlot = -1; public byte dye;
		public sbyte shieldSlot = -1, wingSlot = -1, handOnSlot = -1, handOffSlot = -1, backSlot = -1, frontSlot = -1, shoeSlot = -1, waistSlot = -1, neckSlot = -1, faceSlot = -1, balloonSlot = -1, beardSlot = -1;
	}
	public class Chest
	{
		public int x, y, maxItems; public Item[] item;
		public static int FindChest(int X, int Y) { for (int i = 0; i < Main.chest.Length; i++) if (Main.chest[i] != null && Main.chest[i].x == X && Main.chest[i].y == Y) return i; return -1; }
		public static bool DestroyChest(int X, int Y) { H.T("destroychest " + X + "," + Y); int c = FindChest(X, Y); if (c >= 0) Main.chest[c] = null; return true; }
	}
	public static class NetMessage
	{
		public static void SendData(int msgType, int remoteClient = -1, int ignoreClient = -1, object text = null, int number = 0, float number2 = 0f, float number3 = 0f, float number4 = 0f, int number5 = 0, int number6 = 0, int number7 = 0)
		{ H.T("send " + msgType + " " + number + " " + H.B(number2) + " " + H.B(number3) + " " + H.B(number4) + " " + number5 + " " + number6); }
		public static void SendTileSquare(int whoAmi, int tileX, int tileY, int xSize) { H.T("square " + tileX + "," + tileY + " " + xSize); }
	}
	public static class RemoteClient { public static void CheckSection(int playerIndex, Vector2 position) { H.T("section " + playerIndex + " " + H.B(position.X)); } }
	public static partial class Collision
	{
		public static bool SolidCollision(Vector2 Position, int Width, int Height) { H.T("solid " + H.B(Position.X) + "," + H.B(Position.Y) + " " + Width + "x" + Height); return H.Hash(Position.X, Position.Y, Width) % 3 == 0; }
		public static bool CanHitLine(Vector2 Position1, int Width1, int Height1, Vector2 Position2, int Width2, int Height2) { H.T("hitline " + H.B(Position1.X) + "," + H.B(Position1.Y) + " " + H.B(Position2.X) + "," + H.B(Position2.Y)); return H.Hash(Position2.X, Position2.Y) % 4 != 0; }
		public static bool WetCollision(Vector2 Position, int Width, int Height) { H.T("wet " + H.B(Position.X) + "," + H.B(Position.Y) + " " + Width + "x" + Height); return H.Hash(Position.X, Position.Y, Height) % 4 == 0; }
#include_collision
	}
	public static class Framing
	{
#include_framing
	}
	public static partial class WorldGen
	{
		public static bool crimson;
#include_worldgen
	}
	public class NPC
	{
		public int whoAmI, type; public int idx;
		public static int NewNPC(IEntitySource source, int X, int Y, int Type, int Start = 0, float ai0 = 0f, float ai1 = 0f, float ai2 = 0f, float ai3 = 0f, int Target = 255)
		{ H.T("newnpc " + source + " " + X + "," + Y + " " + Type); int n = 3 + Type % 5; Main.npc[n] = new NPC { type = Type, idx = n }; return n; }
		public void BigMimicSpawnSmoke() { H.T("smoke " + idx); }
#include_npc
	}
	public class Projectile
	{
		public bool active; public int owner, aiStyle, type; public int idx;
		public void Kill() { H.T("kill " + idx); active = false; }
		public static int NewProjectile(IEntitySource spawnSource, Vector2 position, Vector2 velocity, int Type, int Damage, float KnockBack, int Owner = -1, float ai0 = 0f, float ai1 = 0f, float ai2 = 0f)
		{ H.T("newproj " + spawnSource + " " + H.B(position.X) + "," + H.B(position.Y) + " " + H.B(velocity.X) + " " + Type + " " + Damage + " " + H.B(KnockBack) + " " + Owner); return 0; }
		public static void UseGasTrapInChest(int chestIndex, Chest theChest, int gasTrapIndex, int gasOffsetX, int gasOffsetY)
		{ H.T("usegas " + chestIndex + " " + gasTrapIndex + " " + gasOffsetX + "," + gasOffsetY); theChest.item[gasTrapIndex] = new Item(); }
#include_projectile
	}
	public class HermesSound { public int SoundType, SoundStyle, IntendedCooldown; }
	public struct SittingData { public bool isSitting; }
	public partial class Mount
	{
		public enum DismountCheckResult { Succeeded, FailedCCed, FailedNoSpace }
		public class MountDelegatesData { public delegate bool OverrideSizeMethod(Player player, out Vector2? size); public OverrideSizeMethod PlayerSize; }
		public class MountData { public int heightBoost; public MountDelegatesData delegations = new MountDelegatesData(); }
		private static MountData[] mounts;
		public static void SetMounts(MountData[] m) { mounts = m; }
		public bool Active; public int Type, RunningGraceTime, FlyTime; public float DashSpeed, RunSpeed; public int dismountAnswer;
		public DismountCheckResult CanDismountWithResult(Player mountingPlayer) { H.T("candismount"); return (DismountCheckResult)dismountAnswer; }
		public void Dismount(Player mountedPlayer, bool ignoreEffect = false) { H.T("dismount " + ignoreEffect); Active = false; }
#include_mount
	}
	public partial class Player
	{
		public struct CompositeArmData { public bool enabled; public float rotation; }
		public sbyte shield, shoe, handon, handoff, backpack, tail, back, front, waist, neck, faceHead, faceMask, faceFlower, face, balloonFront, balloon, beard;
		public int cShield, cShieldFallback, eocDash, wings, cShoe, cMount, stringColor, yoraiz0rEye, coat, head, body, legs, itemAnimation, direction, height, width, jump, dashDelay;
		public bool shieldRaised, yoraiz0rDarkness, leinforsHair, hasFloatingTube, hasUnicornHorn, hasAngelHalo, hasRainbowCursor, wereWolf, forceWerewolf, hideWolf, boneArmor, frostArmor, hasFootball, pulley, drawingFootball;
		public bool armorEffectDrawShadow, armorEffectDrawShadowSubtle, armorEffectDrawShadowLokis, armorEffectDrawOutlines, armorEffectDrawOutlinesForbidden, armorEffectDrawShadowBasilisk, armorEffectDrawShadowEOCShield, socialGhost;
		public bool controlJump, wet, isPerformingJump_DownDash, stoned, slimeDontHyperJump, male, oldStyleParkour, dripping;
		public byte pulleyDir; public int whoAmI, grapCount, reach, fitAnswer; public float itemRotation, stealth; public Vector2 itemLocation, velocity, position;
		public CompositeArmData compositeBackArm, compositeFrontArm;
		public int[] grappling = new int[20];
		private int FailedNoSpaceCount;
		public bool[] hideVisibleAccessory = new bool[20];
		public int[] ownedProjectileCounts = new int[1000];
		public Item held = new Item();
		public Mount mount = new Mount();
		public SittingData sitting;
		public HermesSound hermesStepSound = new HermesSound();
		public bool Male => male;
		public bool SlimeDontHyperJump => slimeDontHyperJump;
		public Item HeldItem => held;
		public Vector2 Center => new Vector2(position.X + (float)(width / 2), position.Y + (float)(height / 2));
		public Vector2 MountedCenter => new Vector2(position.X + (float)(width / 2), position.Y + 21f + (float)(height % 3));
		public Vector2 TopLeft => position;
		public Vector2 BottomRight => new Vector2(position.X + (float)width, position.Y + (float)height);
		public Vector2 Bottom => new Vector2(position.X + (float)(width / 2), position.Y + (float)height);
		public Vector2 Size => new Vector2(width, height);
		public Rectangle Hitbox => new Rectangle((int)position.X, (int)position.Y, width, height);
		public float Distance(Vector2 Other) { return Vector2.Distance(Center, Other); }
		public bool IsItemSlotUnlockedAndUsable(int slot) => true;
		public Item GetEffectiveArmor(int slot) => held;
		public Item GetEffectiveDye(int slot) => held;
		public IEntitySource GetNPCSource_TileInteraction(int x, int y) { H.T("npcsrc " + x + "," + y); return new Src { Name = "tile " + x + "," + y }; }
		public IEntitySource GetProjectileSource_TileInteraction(int x, int y) { H.T("projsrc " + x + "," + y); return new Src { Name = "ptile " + x + "," + y }; }
		public void ClearGrapplingBlacklist() { H.T("blacklist"); }
		public void Teleport(Vector2 newPos, int Style = 0, int extraInfo = 0) { H.T("teleport " + H.B(newPos.X) + "," + H.B(newPos.Y) + " " + Style); position = newPos; }
		public void Shellphone_Spawn() { H.T("shellphone"); }
		public bool CanFitInSpaceWithSize(Vector2 size, Vector2 offset = default(Vector2)) { H.T("canfit " + H.B(size.X) + "," + H.B(size.Y)); return H.Hash(size.X, size.Y) % 4 != fitAnswer; }
		private void LaunchMinecartHook(int myX, int myY) { H.T("minecarthook " + myX + "," + myY); }
#include_player
	}
	public static class Program
	{
		static ulong _s = 88172645463325252UL;
		static ulong R() { _s ^= _s << 13; _s ^= _s >> 7; _s ^= _s << 17; return _s; }
		static int N(int n) { return (int)(R() % (ulong)n); }
		static readonly ushort[] Types = { 314, 314, 380, 19, 21, 21, 467, 88, 213, 214, 353, 365, 1, 0, 5, 2, 15, 314 };
		static void Fill(object o)
		{
			foreach (var f in o.GetType().GetFields(BindingFlags.Instance | BindingFlags.Public))
			{
				Type t = f.FieldType;
				if (t == typeof(int)) f.SetValue(o, N(3) == 0 ? -1 : N(40));
				else if (t == typeof(sbyte)) f.SetValue(o, (sbyte)(N(3) == 0 ? -1 : N(40)));
				else if (t == typeof(byte)) f.SetValue(o, (byte)N(4));
				else if (t == typeof(bool)) f.SetValue(o, N(2) == 0);
				else if (t == typeof(float)) f.SetValue(o, (N(2000) - 1000) / 37f);
			}
		}
		// The whole world of one case, from its seed (the same on both sides).
		static Player Make(ulong seed, int entry)
		{
			ulong keep = _s; _s = seed | 1;
			H.Salt = (long)(seed >> 3);
			Main.maxTilesX = 60 + N(40); Main.maxTilesY = 70 + N(40);
			Main.netMode = N(3); Main.hardMode = N(4) != 0; Main.myPlayer = N(2); Main.cameraX = N(9000) / 7f; WorldGen.crimson = N(2) == 0;
			for (int i = 0; i < 700; i++) { Main.tileRope[i] = i == 213 || i == 214 || i == 353 || i == 365; TileID.Sets.Platforms[i] = i == 19; TileID.Sets.BasicChest[i] = i == 21 || i == 467 || i == 88; }
			for (int i = 0; i < 60; i++) { MountID.Sets.Cart[i] = i % 7 == 6; MountID.Sets.CanUseHooks[i] = i % 11 == 3; }
			int nullRate = N(3) == 0 ? 4 : 40;
			Main.tile = new Tile[Main.maxTilesX, Main.maxTilesY];
			for (int x = 0; x < Main.maxTilesX; x++)
				for (int y = 0; y < Main.maxTilesY; y++)
					if (N(nullRate) != 0) Main.tile[x, y] = new Tile { act = N(5) != 0, type = Types[N(Types.Length)], frameX = (short)(N(12) * 18), frameY = (short)(N(4) * 18) };
			Main.chest = new Chest[8];
			for (int c = 0; c < 8; c++)
			{
				if (N(3) == 0) continue;
				var ch = new Chest { x = 1 + N(Main.maxTilesX - 3), y = 1 + N(Main.maxTilesY - 3), maxItems = N(4) == 0 ? 3 : 40 };
				ch.item = new Item[40];
				int mode = entry == 8 && N(2) == 0 ? 0 : N(4); int keyAt = N(5);
				for (int i = 0; i < 40; i++)
				{
					if (N(9) == 0) continue;
					int t = mode == 0 ? (i == keyAt ? new[] { 3092, 3091 }[N(2)] : 0) : mode == 1 ? new[] { 0, 0, 0, 5346, 1, 3092 }[N(6)] : N(10) == 0 ? new[] { 3092, 3091, 5346, 2 }[N(4)] : 0;
					ch.item[i] = new Item { type = t, stack = t == 0 ? 0 : 1 + (N(6) == 0 ? 1 : 0) };
				}
				Main.chest[c] = ch;
				if (N(2) == 0 || entry >= 8) Main.tile[ch.x, ch.y] = new Tile { act = true, type = new ushort[] { 21, 467, 88, 21, 15 }[N(5)], frameX = (short)(N(3) == 0 ? (10 + N(5)) * 18 : N(12) * 18), frameY = (short)(N(3) * 18) };
			}
			Main.npc = new NPC[10];
			Main.projectile = new Projectile[1000];
			for (int i = 0; i < 1000; i++) Main.projectile[i] = new Projectile { idx = i, active = N(20) == 0, owner = N(3), aiStyle = N(3) == 0 ? 7 : N(20) };
			var md = new Mount.MountData[60];
			for (int m = 0; m < 60; m++)
			{
				md[m] = new Mount.MountData { heightBoost = N(30) };
				int k = N(4); float sx = N(200) / 3f, sy = N(300) / 7f;
				if (k == 1) md[m].delegations.PlayerSize = (Player pl, out Vector2? size) => { H.T("sizeoverride"); size = new Vector2(sx, sy); return true; };
				else if (k == 2) md[m].delegations.PlayerSize = (Player pl, out Vector2? size) => { H.T("sizeoverride"); size = null; return true; };
				else if (k == 3) md[m].delegations.PlayerSize = (Player pl, out Vector2? size) => { H.T("sizeoverride"); size = new Vector2(sx, sy); return false; };
			}
			Mount.SetMounts(md);
			var p = new Player();
			Fill(p);
			p.width = 20 + N(3) * 6; p.height = 42 + N(3) * 7; p.reach = 1 + N(6);
			p.position = new Vector2(N(Main.maxTilesX * 16) + N(16) / 4f, N(Main.maxTilesY * 16) + N(16) / 4f);
			p.direction = N(2) == 0 ? 1 : -1; p.whoAmI = N(2); p.pulleyDir = (byte)(N(2) == 0 ? 2 : N(3)); p.pulley = N(2) == 0;
			p.compositeBackArm.rotation = (N(200) - 100) / 13f; p.compositeFrontArm.rotation = (N(200) - 100) / 11f; p.itemLocation = new Vector2(N(5000) / 3f, N(3000) / 7f);
			p.grappling[0] = N(2) == 0 ? -1 : N(1000); p.fitAnswer = N(5);
			var mt = new Mount(); Fill(mt); mt.dismountAnswer = N(3); p.mount = mt;
			_s = keep;
			return p;
		}
		static void DumpFields(StringBuilder sb, object o, string pre, int depth)
		{
			foreach (var f in o.GetType().GetFields(BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic))
			{
				object v = f.GetValue(o);
				if (v == null) continue;
				if (v is float fl) sb.Append(pre + f.Name + "=" + H.B(fl) + ";");
				else if (v is Vector2 vv) sb.Append(pre + f.Name + "=" + H.B(vv.X) + "," + H.B(vv.Y) + ";");
				else if (v is Array a) { if (a.Length <= 40) { sb.Append(pre + f.Name + "["); foreach (object e in a) sb.Append(e).Append(','); sb.Append("];"); } }
				else if (f.FieldType.IsPrimitive || f.FieldType.IsEnum) sb.Append(pre + f.Name + "=" + v + ";");
				else if (depth < 2 && !(v is Delegate)) DumpFields(sb, v, pre + f.Name + ".", depth + 1);
			}
		}
		static string World()
		{
			var sb = new StringBuilder();
			sb.Append("cam " + H.B(Main.cameraX) + ";");
			ulong h = 1469598103934665603UL;
			for (int x = 0; x < Main.maxTilesX; x++)
				for (int y = 0; y < Main.maxTilesY; y++)
				{
					Tile t = Main.tile[x, y];
					ulong v = t == null ? 0xFFFFFFUL : (ulong)t.type | (t.act ? 1UL << 16 : 0) | ((ulong)(ushort)t.frameX << 17) | ((ulong)(ushort)t.frameY << 34);
					h = (h ^ v) * 1099511628211UL;
				}
			sb.Append("tiles " + h + ";");
			for (int c = 0; c < Main.chest.Length; c++)
			{
				Chest ch = Main.chest[c];
				if (ch == null) { sb.Append("c-;"); continue; }
				sb.Append("c" + ch.x + "," + ch.y + ":");
				foreach (Item it in ch.item) sb.Append(it == null ? "n" : it.type + "x" + it.stack).Append(' ');
				sb.Append(';');
			}
			for (int n = 0; n < Main.npc.Length; n++) if (Main.npc[n] != null) sb.Append("npc" + n + " " + Main.npc[n].type + " " + Main.npc[n].whoAmI + ";");
			int act = 0; for (int i = 0; i < 1000; i++) if (Main.projectile[i].active) act = act * 31 + i;
			sb.Append("proj " + act + ";");
			return sb.ToString();
		}
		static string Run(int entry, ulong seed, bool native)
		{
			H.Native = native; Player p = Make(seed, entry);
			H.Trace.Clear();
			string ret = "";
			ulong s2 = seed * 0x2545F4914F6CDD1DUL;
			int ax = (int)(s2 >> 40) % (Main.maxTilesX + 4) - 2, ay = (int)(s2 >> 20 & 0xFFFFF) % (Main.maxTilesY + 4) - 2;
			Chest pick = Main.chest[(int)(seed >> 50) % 8];
			if (pick != null && (seed & 64) != 0) { ax = pick.x + (int)(seed >> 7 & 1); ay = pick.y + (int)(seed >> 8 & 1); if ((seed & 512) != 0) { ax = pick.x; ay = pick.y; } }
			if (entry >= 8 && (seed & 1024) != 0) { for (int k = 0; k < 8 && pick == null; k++) pick = Main.chest[k]; if (pick != null) { ax = pick.x; ay = pick.y; } }
			try
			{
				switch (entry)
				{
				case 0: p.ChangeDir((seed & 2) != 0 ? 1 : -1); break;
				case 1: p.RemoveAllGrapplingHooks(); break;
				case 2: p.PlayerNoSpaceTeleport(); break;
				case 3: Call(p, "QuickMinecart"); break;
				case 4: ret = Call(p, "QuickMinecartSnap").ToString(); break;
				case 5:
				{
					int range = 1 + (int)(seed >> 33) % 8;
					if ((seed & 4) != 0) ret = WorldGen.IsRope(ax, ay, range).ToString();
					else { bool r = WorldGen.IsRope(ax, ay, out int top, out int bottom, range); ret = r + " " + top + " " + bottom; }
					break;
				}
				case 6: ret = p.mount.CanMount((int)(seed >> 41) % 60, p).ToString(); break;
				case 7: ret = p.mount.TryDismountWithResult(p).ToString(); break;
				case 8: ret = NPC.BigMimicSummonCheck(ax, ay, p).ToString(); break;
				case 9: ret = Projectile.GasTrapCheck(ax, ay, p).ToString(); break;
				}
			}
			catch (Exception e) { while (e is TargetInvocationException && e.InnerException != null) e = e.InnerException; ret = "threw " + e.GetType().Name; }
			var sb = new StringBuilder(ret + " | " + string.Join(",", H.Trace.ToArray()) + " || ");
			DumpFields(sb, p, "", 0);
			sb.Append(" || ").Append(World());
			return sb.ToString();
		}
		static object Call(Player p, string name) { return typeof(Player).GetMethod(name, BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public).Invoke(p, null); }
		public static int Go()
		{
			if (!Terraria.PortDiag.PlayerMiscBridge.Live) { Console.WriteLine("native path not live"); return 2; }
			long cases = 0, bad = 0, threw = 0;
			string[] names = { "ChangeDir", "RemoveAllGrapplingHooks", "PlayerNoSpaceTeleport", "QuickMinecart", "QuickMinecartSnap", "IsRope", "CanMount", "TryDismountWithResult", "BigMimicSummonCheck", "GasTrapCheck" };
			int rounds = names.Length * 0 + 2500;
			for (int round = 0; round < rounds; round++)
				for (int e = 0; e < 10; e++)
				{
					ulong seed = R();
					string a = Run(e, seed, false), b = Run(e, seed, true);
					cases++;
					if (a.StartsWith("threw")) threw++;
					if (a != b && bad++ < 6)
					{
						int at = 0; while (at < a.Length && at < b.Length && a[at] == b[at]) at++;
						int from = Math.Max(0, at - 200);
						Console.WriteLine("MISMATCH " + names[e] + " round " + round + " at " + at + "\n  managed ..." + a.Substring(from, Math.Min(400, a.Length - from)) + "\n  native  ..." + b.Substring(from, Math.Min(400, b.Length - from)));
					}
				}
			Console.WriteLine("native calls " + Terraria.PortDiag.PlayerMiscBridge.Calls + ", managed throws " + threw);
			Console.WriteLine("DONE cases " + cases + " mismatches " + bad);
			return bad == 0 ? 0 : 1;
		}
	}
	public static class EntryPoint { public static int Main() { return Program.Go(); } }
}
