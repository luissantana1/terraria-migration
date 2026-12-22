// Plan 72, 10b-9g1: differential harness for the native NPC.NewNPC, NPC.ReleaseNPC, WorldGen.PlaceLiquid and Liquid.AddWater (the body behind the
// liquid admission gate). tools/spawn-liquid-diff.sh pastes the pristine text into the stubs (NewNPC, GetAvailableNPCSlot, IsSpawnSlotInUse,
// GiveTownUniqueDataToNPCsThatNeedIt, ReleaseNPC, PlaceLiquid, InWorld, GetLiquidChangeType, GetLiquidMergeTypes, AddWater with the trees'
// reference-record call) with the rewriter's hooks guarded by H.Native, compiles the real NpcNewBridge.cs and LiquidPlaceBridge.cs in, and runs
// on the game's Mono. Each case compares every Main.rand draw, every managed call the bodies make (logged by the stubs) and the final NPC slots,
// tiles and liquid list.
using System;
using System.Collections.Generic;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.Chat;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.ID;
using Terraria.Localization;
using Terraria.ObjectData;

namespace Terraria.PortDiag
{
	internal static class PortDiagEnv { public static readonly bool RustLive = true; }
	public static class LiquidBridge { public static void RecordReferenceAddWater(int x, int y) { H.T("record " + x + "," + y); } }
}

namespace Terraria.Localization
{
	public class NetworkText { public string K; public static NetworkText FromKey(string key, params object[] substitutions) { return new NetworkText { K = key + "/" + substitutions.Length }; } }
}

namespace Terraria.Chat
{
	public static class ChatColors { public static readonly Color BossOrEvent = new Color(175, 75, 255); }
	public static class ChatHelper { public static void BroadcastChatMessage(NetworkText text, Color color, int excludedPlayer = -1) { H.T("chat " + text.K + " " + color.PackedValue.ToString("x")); } }
}

namespace Terraria.DataStructures
{
	public interface IEntitySource { }
	public class Src : IEntitySource { public string N; }
}

namespace Terraria.GameContent
{
	public interface ITownNPCProfile { int RollVariation(); string GetNameForVariant(NPC npc); }
	public class Prof : ITownNPCProfile
	{
		public int RollVariation() { return Main.rand.Next(2); }
		public string GetNameForVariant(NPC npc) { return "v" + npc.townNpcVariationIndex; }
	}
	public class TownNPCProfiles
	{
		public static TownNPCProfiles Instance = new TownNPCProfiles();
		public bool GetProfile(int npcId, out ITownNPCProfile profile) { H.T("getprofile " + npcId); profile = npcId % 3 == 0 ? new Prof() : null; return profile != null; }
	}
}

namespace Terraria.ObjectData
{
	public static class TileObjectData
	{
		public static bool CheckLavaDeath(Tile t) { H.T("lavadeath " + t.type); return t.type % 2 == 0; }
		public static bool CheckWaterDeath(Tile t) { H.T("waterdeath " + t.type); return t.type % 3 == 0; }
	}
}

namespace Terraria.ID
{
	public enum TileChangeType : byte { None, LavaWater, HoneyWater, HoneyLava, ShimmerWater, ShimmerLava, ShimmerHoney }
	public static class NPCID
	{
		public const short Count = 700;
		public static int FromNetId(int id) { return id < 0 ? (-id) % 700 : id; }
		public static class Sets
		{
			public static bool[] SearchSpawnSlotsInReverse = new bool[700];
			public static bool[] CannotSpawnInSlot0 = new bool[700];
		}
	}
}

namespace Terraria
{
	public static class H
	{
		public static bool Native;
		public static List<string> Trace = new List<string>();
		public static void T(string s) { Trace.Add(s); }
	}

	public class UnifiedRandom
	{
		public ulong State;
		public UnifiedRandom(ulong seed) { State = seed * 6364136223846793005UL + 1442695040888963407UL; }
		public int Next(int max) { State = State * 6364136223846793005UL + 1442695040888963407UL; int v = max <= 0 ? 0 : (int)((State >> 33) % (ulong)max); H.T("rand " + max + "=" + v); return v; }
	}

	public class Player { public int direction; }
	public static class Utils { public static void Swap<T>(ref T t1, ref T t2) { T t = t1; t1 = t2; t2 = t; } }

	public static class Collision { public static bool WetCollision(Vector2 Position, int Width, int Height) { H.T("wet " + Position.X + "," + Position.Y + " " + Width + "x" + Height); return ((int)Position.X & 16) != 0; } }

	public static class NetMessage
	{
		public static void SendData(int msgType, int remoteClient = -1, int ignoreClient = -1, NetworkText text = null, int number = 0, float number2 = 0f, float number3 = 0f, float number4 = 0f, int number5 = 0, int number6 = 0, int number7 = 0)
		{ H.T("send " + msgType + " " + number + " " + number2 + " " + number3 + " " + number4); }
		public static void sendWater(int x, int y) { H.T("sendwater " + x + "," + y); }
		public static void SendTileSquare(int whoAmi, int tileX, int tileY, TileChangeType changeType = TileChangeType.None) { H.T("square " + tileX + "," + tileY + " " + changeType); }
	}

	public class Tile
	{
		public ushort type; public byte liquid; public bool act, inact, chk, skp; public byte lt;
		public bool active() { return act; }
		public bool nactive() { return act && !inact; }
		public bool checkingLiquid() { return chk; }
		public void checkingLiquid(bool checkingLiquid) { chk = checkingLiquid; }
		public void skipLiquid(bool skipLiquid) { skp = skipLiquid; }
		public bool lava() { return lt == 1; }
		public byte liquidType() { return lt; }
		public void liquidType(int liquidType) { lt = (byte)liquidType; }
	}

	public class LiquidItem { public int kill, x, y, delay; }

	public static class LiquidBuffer { public static void AddBuffer(int x, int y) { H.T("buffer " + x + "," + y); } }

	public class Liquid
	{
		public static int numLiquid, curMaxLiquid;
		public static void NetSendLiquid(int x, int y) { H.T("netliquid " + x + "," + y); }
#include_liquid
	}

	public static class WorldGen
	{
		public static volatile bool isGeneratingOrLoadingWorld;
		public static void SquareTileFrame(int i, int j, bool resetFrame = true) { H.T("frame " + i + "," + j); }
		public static bool PlaceTile(int i, int j, int Type, bool mute = false, bool forced = false, int plr = -1, int style = 0) { H.T("place " + i + "," + j + " " + Type + " " + mute); Main.tile[i, j].act = true; Main.tile[i, j].type = (ushort)Type; return true; }
		public static void KillTile(int i, int j, bool fail = false, bool effectOnly = false, bool noItem = false) { H.T("kill " + i + "," + j); Main.tile[i, j].act = false; }
#include_worldgen
	}

	public class NPC
	{
		public bool active, CanBeReplacedByOtherNPCs, isLikeATownNPC, noTileCollide, wet, spawnNeedsSyncing, netUpdate, SpawnedFromStatue;
		public string GivenName = "";
		public int townNpcVariationIndex, timeLeft, target, direction, spriteDirection, whoAmI, type, width = 18, height = 40;
		public short releaseOwner = 255;
		public ulong targetSetFrame;
		public Vector2 position;
		public float[] ai = new float[4];
		private bool needsUniqueInfoUpdate = true;
		private static int activeTime = 750;
		public bool NeedsUnique { get { return needsUniqueInfoUpdate; } }
		public static int[] spawnSlotProtected = new int[201];
		public static bool[] ShimmeredTownNPCs = new bool[700];
		public Vector2 Bottom { set { position = new Vector2(value.X - (float)(width / 2), value.Y - (float)height); H.T("bottom " + value.X + "," + value.Y); } }
		public void SetDefaults(int Type) { H.T("defaults " + whoAmI + " " + Type); type = Type; isLikeATownNPC = Type % 4 == 0; noTileCollide = Type % 5 == 0; width = 10 + Type % 30; }
		public void OnSpawn(IEntitySource source) { H.T("onspawn " + whoAmI + " " + (source == null ? "null" : ((Src)source).N)); }
		public NetworkText GetTypeNetName() { return new NetworkText { K = "t" + type }; }
		public void TargetClosest(bool faceTarget = true) { H.T("targetclosest " + whoAmI); }
		public static string getNewNPCName(int npcType) { return "n" + npcType + "_" + Main.rand.Next(5); }
		public static bool CanReleaseNPCs(int who) { H.T("canrelease " + who); return who != 3; }
		public static IEntitySource GetSpawnSource_NPCRelease(int whoReleasedIt) { return new Src { N = "release" + whoReleasedIt }; }
		internal static NPC NewNPCInstanceInSlot(int slot, byte generation = 0) { H.T("instance " + slot); NPC n = new NPC(); Main.npc[slot] = n; n.whoAmI = slot; return n; }
#include_npc
	}

	public class Main
	{
		public static UnifiedRandom rand;
		public static NPC[] npc = new NPC[201];
		public static int maxNPCs = 200, netMode, myPlayer, maxTilesX, maxTilesY;
		public static bool getGoodWorld;
		public static bool[] npcCatchable = new bool[700];
		public static Player[] player = new Player[256];
		public static ulong EverLastingTicker;
		public static Tile[,] tile;
		public static bool[] tileSolid = new bool[700], tileSolidTop = new bool[700];
		public static LiquidItem[] liquid = new LiquidItem[2000];
	}

	public static class Program
	{
		static ulong _s = 88172645463325252UL;
		static ulong R() { _s ^= _s << 13; _s ^= _s >> 7; _s ^= _s << 17; return _s; }
		static int N(int n) { return (int)(R() % (ulong)n); }
		const int W = 40, Hh = 40;

		static void World(ulong seed)
		{
			ulong keep = _s; _s = seed | 1;
			Main.rand = new UnifiedRandom(R());
			Main.getGoodWorld = N(2) == 0; Main.netMode = N(3); Main.myPlayer = N(2) == 0 ? 0 : 255; Main.EverLastingTicker = (ulong)N(100000);
			int busy = N(4);
			for (int i = 0; i <= 200; i++)
			{
				Main.npc[i] = new NPC { whoAmI = i, active = busy == 3 ? i < 200 : N(busy == 0 ? 6 : 2) == 0, CanBeReplacedByOtherNPCs = N(15) == 0 };
				NPC.spawnSlotProtected[i] = N(8) == 0 ? N(3) : 0;
			}
			for (int t = 0; t < 700; t++)
			{
				NPCID.Sets.SearchSpawnSlotsInReverse[t] = t % 11 == 0; NPCID.Sets.CannotSpawnInSlot0[t] = t % 7 == 0; Main.npcCatchable[t] = t % 2 == 0; NPC.ShimmeredTownNPCs[t] = t % 8 == 0;
				Main.tileSolid[t] = t % 3 != 0; Main.tileSolidTop[t] = t % 10 == 0;
			}
			for (int i = 0; i < 256; i++) Main.player[i] = new Player { direction = N(2) == 0 ? -1 : 1 };
			Main.maxTilesX = W - N(3); Main.maxTilesY = Hh - N(3);
			Main.tile = new Tile[W, Hh];
			for (int i = 0; i < W; i++) for (int j = 0; j < Hh; j++) if (N(12) != 0) Main.tile[i, j] = new Tile { type = (ushort)N(30), act = N(2) == 0, inact = N(8) == 0, liquid = (byte)(N(3) == 0 ? 0 : N(256)), lt = (byte)N(4), chk = N(6) == 0 };
			for (int i = 0; i < Main.liquid.Length; i++) Main.liquid[i] = new LiquidItem();
			Liquid.curMaxLiquid = 1000; Liquid.numLiquid = N(4) == 0 ? 999 : N(900);
			WorldGen.isGeneratingOrLoadingWorld = N(5) == 0;
			_s = keep;
		}

		static string Snapshot()
		{
			var sb = new StringBuilder();
			for (int i = 0; i <= 200; i++)
			{
				NPC n = Main.npc[i];
				if (!n.active && n.type == 0) continue;
				sb.Append(i).Append(':').Append(n.active ? 'a' : '.').Append(n.type).Append(' ').Append(n.GivenName).Append(' ').Append(n.townNpcVariationIndex).Append(' ').Append(n.NeedsUnique)
					.Append(' ').Append(n.position.X).Append(',').Append(n.position.Y).Append(' ').Append(n.timeLeft).Append(' ').Append(n.wet).Append(' ').Append(n.ai[0]).Append(',').Append(n.ai[1]).Append(',').Append(n.ai[2]).Append(',').Append(n.ai[3])
					.Append(' ').Append(n.target).Append(' ').Append(n.targetSetFrame).Append(' ').Append(n.spawnNeedsSyncing).Append(' ').Append(n.releaseOwner).Append(' ').Append(n.netUpdate).Append(' ').Append(n.direction).Append(n.spriteDirection).Append(n.SpawnedFromStatue).Append(n.CanBeReplacedByOtherNPCs).Append(';');
			}
			for (int i = 0; i <= 200; i++) sb.Append(NPC.spawnSlotProtected[i]);
			for (int i = 0; i < W; i++) for (int j = 0; j < Hh; j++) { Tile t = Main.tile[i, j]; if (t != null) sb.Append(t.act ? 'a' : '.').Append(t.type).Append('/').Append(t.liquid).Append('/').Append(t.lt).Append(t.chk ? 'c' : '-').Append(t.skp ? 's' : '-'); }
			sb.Append(" liquid ").Append(Liquid.numLiquid);
			for (int i = 0; i < Liquid.numLiquid && i < Main.liquid.Length; i++) { LiquidItem l = Main.liquid[i]; if (l.x != 0 || l.y != 0) sb.Append(' ').Append(i).Append('=').Append(l.x).Append(',').Append(l.y).Append(',').Append(l.kill).Append(',').Append(l.delay); }
			return sb.ToString();
		}

		static string Run(int method, ulong ws, int[] a, bool native)
		{
			H.Native = native;
			World(ws);
			H.Trace.Clear();
			string ret = "";
			try
			{
				switch (method)
				{
				case 0: ret = NPC.NewNPC(new Src { N = "caller" }, a[0], a[1], a[2], a[3], a[4] * 0.5f, a[5], -a[6], 0.25f, a[7]).ToString(); break;
				case 1: ret = NPC.ReleaseNPC(a[0], a[1], a[2], a[3], a[8]).ToString(); break;
				case 2: ret = WorldGen.PlaceLiquid(a[9], a[10], (byte)a[11], (byte)a[12]).ToString(); break;
				case 3: Liquid.AddWater(a[9], a[10]); break;
				}
			}
			catch (Exception e)
			{
				while (e.InnerException != null) e = e.InnerException;
				ret = "threw " + e.GetType().Name;
			}
			return ret + " | " + string.Join(" | ", H.Trace.ToArray()) + " || " + Snapshot();
		}

		static readonly int[] Types = { 46, 62, 50, 583, 584, 585, 356, 148, 614, 1, 4, 12, 22, 24, 36, 40, 299, 300, 538, -3, -10, 699, 700, 800 };

		public static int Go()
		{
			if (!Terraria.PortDiag.NpcNewBridge.Live || !Terraria.PortDiag.LiquidPlaceBridge.Live) { Console.WriteLine("native path not live"); return 2; }
			long cases = 0, mismatches = 0;
			string[] names = { "NewNPC", "ReleaseNPC", "PlaceLiquid", "AddWater" };
			for (int round = 0; round < 25000; round++)
				for (int method = 0; method < 4; method++)
				{
					ulong ws = R();
					int[] a = { N(4000), N(3000), Types[N(Types.Length)], N(3) == 0 ? N(200) : 0, N(9), N(5), N(3), N(3) == 0 ? N(255) : 255, N(5), N(W + 4) - 2, N(Hh + 4) - 2, N(4), N(256) };
					if (method == 1 && N(2) == 0) a[3] = N(6);
					string x = Run(method, ws, a, false), y = Run(method, ws, a, true);
					cases++;
					if (x != y && mismatches++ < 6)
					{
						int at = 0; while (at < x.Length && at < y.Length && x[at] == y[at]) at++;
						int from = Math.Max(0, at - 250);
						Console.WriteLine("MISMATCH " + names[method] + " round " + round + " at " + at + "\n  managed ..." + x.Substring(from, Math.Min(500, x.Length - from)) + "\n  native  ..." + y.Substring(from, Math.Min(500, y.Length - from)));
					}
				}
			Console.WriteLine("native calls new " + Terraria.PortDiag.NpcNewBridge.CallsNew + " release " + Terraria.PortDiag.NpcNewBridge.CallsRelease + " place " + Terraria.PortDiag.LiquidPlaceBridge.CallsPlace + " add " + Terraria.PortDiag.LiquidPlaceBridge.CallsAdd);
			Console.WriteLine("DONE cases " + cases + " mismatches " + mismatches);
			return mismatches == 0 ? 0 : 1;
		}
	}

	public static class EntryPoint { public static int Main() { return Program.Go(); } }
}
