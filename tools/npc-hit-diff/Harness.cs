// Plan 72, 10b-10a: differential harness for the native NPC.HitEffect. tools/npc-hit-diff.sh pastes the pristine text into the stubs below:
// HitEffect cut after the last ported part (with the rewriter's hook guarded by H.Native), AI_113_WindyBalloon_GetSlaveNPC,
// AI_121_QueenSlime_GetDustColor, the Entity getters, the Utils helpers, Main.hslToRgb/hue2rgb, Dust.NewDustDirect/NewDustPerfect/CloneDust and
// Gore.NewGorePerfect/NewGoreDirect. It compiles that with the real csharp/common/PortDiag/NpcHitBridge.cs against the game's Mono BCL and
// FNA.dll and runs it on the game's own Mono runtime. Each case runs the managed body and the native one from the same state and compares every
// Main.rand draw, every dust and gore spawn, every managed call (AddBuff, Transform, SendData, ...) and the final dust, gore, NPC and static state.
using System;
using System.Collections.Generic;
using System.Text;
using Microsoft.Xna.Framework;
using ReLogic.Utilities;
using Terraria;
using Terraria.Audio;
using Terraria.GameContent.Events;
using Terraria.DataStructures;
using Terraria.GameContent.Drawing;
using Terraria.ID;

namespace Terraria.PortDiag
{
	internal static class PortDiagEnv { public static readonly bool RustLive = true; }
}

namespace ReLogic.Utilities
{
	public struct SlotId
	{
		public float F;
		public static SlotId FromFloat(float f) { return new SlotId { F = f }; }
	}
}

namespace Terraria.Audio
{
	public class ActiveSound
	{
		public float F;
		public void Stop() { Terraria.H.T("soundstop " + Terraria.H.F(F)); }
	}

	public static class SoundEngine
	{
		public static void PlaySound(int type, int x = -1, int y = -1, int Style = 1) { Terraria.H.T("playsound " + type + " " + x + "," + y + " " + Style); }
		public static void PlaySound(string style, Vector2 position) { Terraria.H.T("playsound " + style + " " + Terraria.H.F(position.X) + "," + Terraria.H.F(position.Y)); }
		public static ActiveSound GetActiveSound(SlotId id)
		{
			Terraria.H.T("getsound " + Terraria.H.F(id.F));
			return ((int)id.F & 1) == 0 ? new ActiveSound { F = id.F } : null;
		}
	}
}

namespace Terraria.GameContent.Events
{
	public static class DD2Event
	{
		public static void CheckProgress(int slainMonsterID) { Terraria.H.T("dd2progress " + slainMonsterID); }
	}

	public class MoonlordDeathDrama
	{
		public static void ThrowPieces(Vector2 MoonlordCoreCenter, int DramaSeed) { Terraria.H.T("throwpieces " + Terraria.H.F(MoonlordCoreCenter.X) + "," + Terraria.H.F(MoonlordCoreCenter.Y) + " " + DramaSeed); }
	}
}

namespace Terraria.ID
{
	public static class SoundID { public const string Item10 = "Item10"; }
	public static class NPCID
	{
		public static class Sets
		{
#include_sets
		}
	}
}

namespace Terraria.GameContent.Drawing
{
	public enum ParticleOrchestraType { None, ShimmerArrow }
	public struct ParticleOrchestraSettings { public Vector2 PositionInWorld, MovementVector; }
	public static class ParticleOrchestrator
	{
		public static void RequestParticleSpawn(bool clientOnly, ParticleOrchestraType type, ParticleOrchestraSettings s, int? overrideInvokingPlayerIndex = null)
		{
			Terraria.H.T("particle " + clientOnly + " " + type + " " + Terraria.H.F(s.PositionInWorld.X) + "," + Terraria.H.F(s.PositionInWorld.Y) + " " + Terraria.H.F(s.MovementVector.X) + "," + Terraria.H.F(s.MovementVector.Y));
		}
	}
}

namespace Terraria.DataStructures
{
	public interface IEntitySource { }
	public class EntitySource_Stub : IEntitySource { public string Name; }
}

namespace Terraria
{
	public static class H
	{
		public static bool Native, Client, Full;
		public static List<string> Trace = new List<string>();
		public static void T(string s) { Trace.Add(s); }
		public static bool[] Set(params int[] on) { var r = new bool[697]; foreach (int i in on) r[i] = true; return r; }
		// Mutation mode: the active literal changes; the literals a case passes are noted.
		public static int Active = -1;
		public static HashSet<int> Seen = new HashSet<int>();
		public static Dictionary<int, int> Val = new Dictionary<int, int>();
		public static int CaseLife;
		public static int M(int id, int v) { Seen.Add(id); Val[id] = v; return id == Active ? v + 1 : v; }
		public static float M(int id, float v) { Seen.Add(id); return id == Active ? v + 0.125f : v; }
		public static double M(int id, double v) { Seen.Add(id); return id == Active ? v + (v > 9 ? 9.0 : 0.125) : v; }
		public static string F(float f) { return BitConverter.ToInt32(BitConverter.GetBytes(f), 0).ToString("x"); }
	}

	internal static class MathF { public const float PI = 3.1415927f; }

	public enum PartyHatColor { None, Blue, Pink, Cyan, Purple, White, Count = 5 }

	public class UnifiedRandom
	{
		public ulong State;
		public UnifiedRandom(ulong seed) { State = seed * 6364136223846793005UL + 1442695040888963407UL; }
		private ulong Step() { State = State * 6364136223846793005UL + 1442695040888963407UL; return State >> 11; }
		public int Next(int max) { int v = max <= 0 ? 0 : (int)(Step() % (ulong)max); H.T("rand " + max + "=" + v); return v; }
		public int Next(int min, int max) { int v = max <= min ? min : min + (int)(Step() % (ulong)(max - min)); H.T("rand " + min + "," + max + "=" + v); return v; }
		public double NextDouble() { double d = (Step() & ((1UL << 53) - 1)) / (double)(1UL << 53); H.T("double " + BitConverter.DoubleToInt64Bits(d).ToString("x")); return d; }
	}

	public static class Utils
	{
#include_utils
	}

	public class Tile
	{
		public bool act, lav, hon, solid; public byte liquid;
		public void lava(bool lava) { lav = lava; }
		public void honey(bool honey) { hon = honey; }
		public bool nactive() { return act; }
		public bool lava() { return lav; }
	}

	public class Player
	{
		public Vector2 position; public int width = 20, height = 42;
		public Vector2 Center { get { return new Vector2(position.X + (float)width / 2f, position.Y + (float)height / 2f); } }
	}

	public static class WorldGen
	{
		public static class Skyblock { public static bool lowTiles; }
		public static bool SolidTile(int i, int j, bool noDoors = false) { H.T("solidtile " + i + "," + j); try { return Main.tile[i, j].solid; } catch { } return false; }
		public static void SquareTileFrame(int i, int j, bool resetFrame = true) { Tile t = Main.tile[i, j]; H.T("frame " + i + "," + j + " " + t.liquid + " " + t.lav + " " + t.hon); if (((i * 5 + j) & 15) == 7) throw new InvalidOperationException("frame"); }
	}

	public static class Collision
	{
		public static bool SolidTiles(int startX, int endX, int startY, int endY) { H.T("solidtiles " + startX + "," + endX + "," + startY + "," + endY); return ((startX * 7 + startY * 13) & 3) == 0; }
		public static bool CanHitLine(Vector2 Position1, int Width1, int Height1, Vector2 Position2, int Width2, int Height2)
		{
			H.T("canhitline " + H.F(Position1.X) + "," + H.F(Position1.Y) + " " + Width1 + "x" + Height1 + " " + H.F(Position2.X) + "," + H.F(Position2.Y) + " " + Width2 + "x" + Height2);
			return ((int)Position2.X & 1) == 0;
		}
	}

	public class Projectile
	{
		public static int NewProjectile(IEntitySource spawnSource, float X, float Y, float SpeedX, float SpeedY, int Type, int Damage, float KnockBack, int Owner = -1, float ai0 = 0f, float ai1 = 0f, float ai2 = 0f)
		{
			H.T("newproj " + ((EntitySource_Stub)spawnSource).Name + " " + H.F(X) + "," + H.F(Y) + " " + H.F(SpeedX) + "," + H.F(SpeedY) + " t" + Type + " d" + Damage + " kb" + H.F(KnockBack) + " o" + Owner);
			return 7;
		}
	}

	public static class NetMessage
	{
		public static void SendData(int msgType, int remoteClient = -1, int ignoreClient = -1, object text = null, int number = 0, float number2 = 0f, float number3 = 0f, float number4 = 0f, int number5 = 0, int number6 = 0, int number7 = 0)
		{
			H.T("senddata " + msgType + " " + remoteClient + " " + ignoreClient + " " + number);
		}
	}

	public class Dust
	{
		public Vector2 position, velocity; public float fadeIn, scale, rotation; public bool noGravity, noLight, active; public Color color;
		public int type, alpha, dustIndex; public Rectangle frame; public object shader, customData;
		static int _next;
		public static void Reset() { _next = 0; for (int i = 0; i <= 6000; i++) Main.dust[i] = new Dust { dustIndex = i }; }
		public static int NewDust(Vector2 Position, int Width, int Height, int Type, float SpeedX = 0f, float SpeedY = 0f, int Alpha = 0, Color newColor = default(Color), float Scale = 1f)
		{
			H.T("newdust " + H.F(Position.X) + "," + H.F(Position.Y) + " " + Width + "x" + Height + " t" + Type + " s" + H.F(SpeedX) + "," + H.F(SpeedY) + " a" + Alpha + " c" + newColor.PackedValue.ToString("x") + " sc" + H.F(Scale));
			if (!H.Client || _next >= 5990) return 6000;
			// A client-like spawn: the slot, a random offset and velocity drawn from Main.rand (as vanilla's NewDust does on a client).
			int i = _next++;
			Dust d = Main.dust[i];
			d.active = true; d.type = Type; d.alpha = Alpha; d.color = newColor; d.noGravity = false; d.fadeIn = 0f; d.rotation = 0f; d.noLight = false;
			d.position = new Vector2(Position.X + Main.rand.Next(Math.Max(1, Width - 4 + 1)) + 4f, Position.Y + Main.rand.Next(Math.Max(1, Height - 4 + 1)) + 4f);
			d.velocity = new Vector2((float)Main.rand.Next(-20, 21) * 0.1f + SpeedX, (float)Main.rand.Next(-20, 21) * 0.1f + SpeedY);
			if ((Type == 5 || Type == 228) && Main.rand.Next(7) == 0) d.velocity = new Vector2(float.NaN, 0f);
			d.scale = 1f + (float)Main.rand.Next(-20, 21) * 0.01f; d.scale *= Scale;
			return i;
		}
#include_dust
	}

	public class Gore
	{
		public Vector2 position, velocity; public float scale, rotation; public int type, alpha, timeLeft; public bool active;
		static int _next;
		public static void Reset() { _next = 0; for (int i = 0; i <= 600; i++) Main.gore[i] = new Gore(); }
		public static int NewGore(Vector2 Position, Vector2 Velocity, int Type, float Scale = 1f)
		{
			H.T("newgore " + H.F(Position.X) + "," + H.F(Position.Y) + " v" + H.F(Velocity.X) + "," + H.F(Velocity.Y) + " t" + Type + " sc" + H.F(Scale));
			if (!H.Client || _next >= 590) return 600;
			int i = _next++;
			Gore g = Main.gore[i];
			g.active = true; g.type = Type; g.scale = Scale; g.position = Position; g.rotation = 0f; g.alpha = 0; g.timeLeft = 600;
			g.velocity = new Vector2(Velocity.X + (float)Main.rand.Next(-10, 11) * 0.1f, Velocity.Y + (float)Main.rand.Next(-10, 11) * 0.1f);
			return i;
		}
#include_gore
	}

	public class Main
	{
		public static UnifiedRandom rand;
		public static Dust[] dust = new Dust[6001];
		public static Gore[] gore = new Gore[601];
		public static NPC[] npc = new NPC[201];
		public static int maxDustToDraw = 5999, maxNPCs = 200, netMode, myPlayer;
		public static bool expertMode, remixWorld, getGoodWorld; public static int maxTilesY = 2400, screenWidth = 1920; public static Vector2 screenPosition;
		public static Player[] player = new Player[256];
		public static Tile[,] tile;
#include_hsl
	}

	public class NPC
	{
		public Vector2 position, velocity;
		public int width, height, type, life, lifeMax, whoAmI, spriteDirection, direction, alpha, target;
		public Color color;
		public Vector2[] oldPos = new Vector2[0];
		public IEntitySource GetSpawnSource_NPCHurt() { return new EntitySource_Stub { Name = "hurt" + whoAmI }; }
		public IEntitySource GetSpawnSource_ForProjectile() { return new EntitySource_Stub { Name = "proj" + whoAmI }; }
		public static int CountNPCS(int Type) { int c = 0; for (int i = 0; i < 200; i++) if (Main.npc[i].active && Main.npc[i].type == Type) c++; H.T("count " + Type + "=" + c); return c; }
		public static int NewNPC(IEntitySource source, int X, int Y, int Type, int Start = 0, float ai0 = 0f, float ai1 = 0f, float ai2 = 0f, float ai3 = 0f, int Target = 255)
		{
			H.T("newnpc " + ((EntitySource_Stub)source).Name + " " + X + "," + Y + " t" + Type + " s" + Start);
			for (int i = Start; i < 200; i++)
				if (!Main.npc[i].active) { NPC o = Main.npc[i]; o.active = true; o.type = Type; o.position = new Vector2(X, Y); o.velocity = Vector2.Zero; return i; }
			return 200;
		}
		public float rotation, scale = 1f;
		public float[] ai = new float[4], localAI = new float[4];
		public bool active, townNPC, daybreak, netUpdate, dontTakeDamage, friendly, shimmerVariant, usesHat;
		public bool[] buffImmune = new bool[400];
		public PartyHatColor hatColor;
		public static bool unlockedSlimePurpleSpawn, mechQueen;
		public static bool IsMechQueenUp { get { H.T("mechqueen"); return mechQueen; } }
		public int altTexture; public bool wet;
		public void SetDefaults(int Type) { H.T("setdefaults " + whoAmI + " " + Type); type = Type < 0 ? 1 : Type; velocity = new Vector2(0.25f, -0.5f); lifeMax = 25 + Math.Abs(Type); life = lifeMax; for (int i = 0; i < 4; i++) ai[i] = 0f; }
		public bool IsShimmerVariant { get { return shimmerVariant; } }
		public bool UsesPartyHat() { H.T("usespartyhat " + whoAmI); return usesHat; }
		public PartyHatColor GetPartyHatColor() { H.T("hatcolor " + whoAmI); return hatColor; }
		public void Transform(int newType, float ai0 = 0f, float ai1 = 0f, float ai2 = 0f, float ai3 = 0f, bool withReposition = true)
		{
			H.T("transform " + whoAmI + " " + newType);
			type = newType; lifeMax = 250; life = 250; width = 30; height = 26; townNPC = true; velocity = new Vector2(velocity.X * 0.5f, 0f);
		}
		public void AddBuff(int type, int time, bool quiet = false) { H.T("addbuff " + whoAmI + " " + type + " " + time); }
#include_entity
#include_npc
	}

	public static class Program
	{
		static ulong _s = 88172645463325252UL;
		static ulong R() { _s ^= _s << 13; _s ^= _s >> 7; _s ^= _s << 17; return _s; }
		static int N(int n) { return (int)(R() % (ulong)n); }
		static float Fl(int range) { return (N(range * 64) - range * 32) / 32f; }

		// The types of part a1, the party-hat town NPCs, 686's 680 and some others.
		static readonly int[] Types = {
			686, 690, 594, 661, 521, 668, 636, 657, 658, 659, 660, 667, 676, 552, 553, 554, 561, 562, 563, 555, 556, 557, 551, 572, 573,
			574, 575, 570, 571, 568, 569, 558, 559, 560, 566, 567, 576, 577, 564, 565, 578, 620, 619, 618, 541, 546,
			38, 207, 17, 18, 227, 229, 142, 453, 178, 353, 368, 108, 588, 22, 680, 0, 1, 70, 579, 612, 664,
			378, 437, 398, 488, 583, 584, 585, 513, 514, 515, 510, 511, 512, 621, 622, 623, 518, 416, 419, 412, 413, 414, 415, 417, 418,
			516, 519, 522, 426, 427, 429, 429, 429, 425, 428, 424, 423, 421, 420, 406, 405, 405, 409, 410, 407, 402, 402, 411,
			1, 16, 81, 121, 59, 60, 151, 50, 113, 114, 115, 116, 134, 135, 136, 388, 491, 632, 262, 265, 35, 68, 36, 590, 591, 69, 582, 371, 677, 25, 83,
		};

		static string Snapshot()
		{
			var sb = new StringBuilder();
			for (int i = 0; i <= 6000; i++)
			{
				Dust d = Main.dust[i];
				if (!d.active && i != 6000 && i != 5999) continue;
				sb.Append(i).Append(':').Append(H.F(d.position.X)).Append(',').Append(H.F(d.position.Y)).Append(' ').Append(H.F(d.velocity.X)).Append(',').Append(H.F(d.velocity.Y))
					.Append(' ').Append(H.F(d.scale)).Append(' ').Append(H.F(d.fadeIn)).Append(' ').Append(H.F(d.rotation)).Append(' ').Append(d.noGravity ? 'g' : '-').Append(d.noLight ? 'l' : '-')
					.Append(' ').Append(d.color.PackedValue.ToString("x")).Append(" a").Append(d.alpha).Append(" t").Append(d.type).Append(';');
			}
			for (int i = 0; i <= 600; i++)
			{
				Gore g = Main.gore[i];
				if (!g.active && i != 600) continue;
				sb.Append('G').Append(i).Append(':').Append(H.F(g.position.X)).Append(',').Append(H.F(g.position.Y)).Append(' ').Append(H.F(g.velocity.X)).Append(',').Append(H.F(g.velocity.Y))
					.Append(' ').Append(H.F(g.rotation)).Append(' ').Append(H.F(g.scale)).Append(" t").Append(g.type).Append(" a").Append(g.alpha).Append(" l").Append(g.timeLeft).Append(';');
			}
			for (int i = 0; i < 201; i++)
			{
				NPC n = Main.npc[i];
				sb.Append('N').Append(i).Append(':').Append(n.type).Append(' ').Append(n.life).Append('/').Append(n.lifeMax).Append(' ').Append(H.F(n.position.X)).Append(',').Append(H.F(n.position.Y))
					.Append(' ').Append(H.F(n.ai[0])).Append(',').Append(H.F(n.ai[1])).Append(',').Append(H.F(n.ai[2])).Append(',').Append(H.F(n.ai[3])).Append(' ').Append(n.netUpdate ? 'u' : '-')
					.Append(' ').Append(H.F(n.velocity.X)).Append(',').Append(H.F(n.velocity.Y)).Append(' ').Append(H.F(n.localAI[0])).Append(',').Append(H.F(n.localAI[1])).Append(n.active ? 'A' : '-').Append(';');
			}
			if (Main.tile != null)
				foreach (Tile t in Main.tile) if (t != null) sb.Append(t.liquid).Append(t.lav ? 'l' : '-').Append(t.hon ? 'h' : '-');
			sb.Append(" slime ").Append(NPC.unlockedSlimePurpleSpawn);
			return sb.ToString();
		}

		// NPC_HIT_TYPES (comma list): only these types, with the boundary lives more often; NPC_HIT_IDS: only these mutants.
		static readonly int[] Focus = Ints("NPC_HIT_TYPES"), Ids = Ints("NPC_HIT_IDS");
		static int[] Ints(string name) { string v = Environment.GetEnvironmentVariable(name); return string.IsNullOrEmpty(v) ? null : Array.ConvertAll(v.Split(','), int.Parse); }

		static string Run(ulong seed, bool native, out int type)
		{
			ulong keep = _s; _s = seed | 1;
			H.Native = native; H.Client = N(3) != 0; H.Full = N(2) == 0;
			Main.rand = new UnifiedRandom(R());
			Main.netMode = N(3);
			NPC.unlockedSlimePurpleSpawn = N(2) == 0;
			Main.maxDustToDraw = N(3) == 0 ? N(20) : 5999;
			Dust.Reset(); Gore.Reset();
			if (N(4) == 0) { Main.dust[6000].velocity = new Vector2(N(9) - 4, N(9) - 4); Main.dust[6000].scale = N(5); }
			int me = N(200);
			for (int i = 0; i < 201; i++)
			{
				var o = new NPC { whoAmI = i, active = N(3) != 0, type = N(5) == 0 ? 1 : N(690), lifeMax = N(12), dontTakeDamage = N(9) == 0, friendly = N(9) == 0, townNPC = N(9) == 0 };
				o.buffImmune[189] = N(6) == 0;
				o.width = 8 + N(60); o.height = 8 + N(60);
				o.position = new Vector2(1000f + Fl(150), 1000f + Fl(150));
				o.ai[0] = N(3) == 0 ? -999f : N(4); o.ai[3] = N(3);
				Main.npc[i] = o;
			}
			NPC n = Main.npc[me];
			type = n.type = N(4) != 0 ? N(697) : Types[N(Types.Length)];
			if (Focus != null) type = n.type = Focus[N(Focus.Length)];
			n.active = N(20) != 0;
			n.lifeMax = N(8) == 0 ? 1 + N(5) : 1 + N(3000);
			n.life = N(2) == 0 ? -N(40) : 1 + N(n.lifeMax + 5);
			if (N(Focus != null ? 3 : 6) == 0) n.life = N(2); // the boundary of `life > 0` and `life <= 0`
			H.CaseLife = n.life;
			n.width = 4 + N(200); n.height = 4 + N(200);
			n.position = new Vector2(1000f + Fl(120), 1000f + Fl(120));
			n.velocity = new Vector2(Fl(8), Fl(8));
			n.rotation = N(4) == 0 ? 0f : Fl(4); n.scale = N(3) == 0 ? 1f : 0.5f + N(100) / 50f;
			n.spriteDirection = N(3) - 1; n.direction = N(2) * 2 - 1; n.alpha = N(256);
			n.townNPC = N(3) == 0; n.shimmerVariant = N(2) == 0; n.daybreak = N(5) == 0; n.usesHat = N(3) != 0; n.hatColor = (PartyHatColor)N(6);
			n.ai[2] = N(4) == 0 ? Fl(4) : N(4); n.ai[3] = N(3) == 0 ? -1f : N(4) == 0 ? 250f : N(201);
			for (int k = 0; k < 4; k++) n.localAI[k] = N(4) == 0 ? Fl(40) : N(9);
			if (N(3) == 0 && n.ai[3] >= 0 && n.ai[3] < 200) { NPC s = Main.npc[(int)n.ai[3]]; s.active = true; s.type = 1; s.ai[0] = -999f; }
			int hd = N(5) == 0 ? 0 : N(2) * 2 - 1;
			double dmg = N(4) == 0 ? N(400) + N(100) / 7.0 : N(60);
			if (N(6) == 0) dmg = N(2) == 0 ? 9999.0 : 1337.0;
			n.color = new Color(N(256), N(256), N(256), N(256));
			n.oldPos = new Vector2[N(4) == 0 ? 0 : N(12)];
			for (int k = 0; k < n.oldPos.Length; k++) n.oldPos[k] = N(8) == 0 ? Vector2.Zero : new Vector2(1000f + Fl(100), 1000f + Fl(100));
			Main.myPlayer = N(3);
			n.target = N(3);
			for (int k = 0; k < 3; k++) Main.player[k] = new Player { position = N(3) == 0 ? new Vector2(1000f + N(3000), 1000f + Fl(200)) : new Vector2(1000f + Fl(300), 1000f + Fl(300)) };
			if (n.type == 429)
			{
				// Only 429 reads tiles; a smaller grid sometimes, so the search can run off it (vanilla throws there too).
				int gw = N(4) == 0 ? 90 : 200;
				Main.tile = new Tile[gw, gw];
				for (int x = 0; x < gw; x++) for (int y = 0; y < gw; y++) Main.tile[x, y] = new Tile { act = N(4) == 0, lav = N(9) == 0 };
			}
			if ((n.type == 405 || n.type == 406) && N(2) == 0)
			{
				// 405's split counts the 405s and 406s alive: around its thresholds (4, 7, 10).
				int want = N(13);
				for (int i = 0; i < 200 && want > 0; i++) if (i != me) { NPC o = Main.npc[i]; o.active = true; o.type = N(2) == 0 ? 405 : 406; want--; }
			}
			if (n.type == 488 && N(2) == 0) dmg = 15 + N(110) + (N(3) == 0 ? N(100) / 100.0 : 0.0);
			n.altTexture = N(6); n.wet = N(2) == 0; NPC.mechQueen = N(2) == 0;
			Main.expertMode = N(3) != 0; Main.remixWorld = N(2) == 0; Main.getGoodWorld = N(2) == 0; WorldGen.Skyblock.lowTiles = N(3) == 0;
			Main.maxTilesY = N(2) == 0 ? 250 + N(120) : 2400; Main.screenWidth = 60 + N(400); Main.screenPosition = new Vector2(1000f + Fl(100), 1000f + Fl(100));
			if (N(12) == 0) for (int i = 0; i < 200; i++) Main.npc[i].active = true; // no free slot: NewNPC answers 200
			if (n.type == 1 && N(2) == 0) n.ai[1] = 1345f;
			if (n.type == 388 && N(2) == 0) n.ai[0] = 3f;
			if (n.type == 135 && N(2) == 0) n.ai[2] = 0f;
			if (N(3) == 0) n.localAI[0] = 0f;
			if (n.type >= 32 && n.type <= 36) { if (N(2) == 0) n.ai[3] = 1f; if (N(2) == 0) n.localAI[3] = 1f; }
			if (n.type == 59 || n.type == 60 || n.type == 151)
			{
				// The lava slimes' tiles; a small grid, a null tile and a throwing SquareTileFrame end vanilla's try blocks.
				int gw = N(4) == 0 ? 62 + N(12) : 100;
				Main.tile = new Tile[gw, gw];
				for (int x = 0; x < gw; x++) for (int y = 0; y < gw; y++) Main.tile[x, y] = N(200) == 0 ? null : new Tile { solid = N(3) == 0, liquid = (byte)(N(2) == 0 ? 0 : N(256)), hon = N(3) == 0 };
			}
			else if (n.type != 429) Main.tile = null;
			_s = keep;
			H.Trace.Clear();
			string ret = "";
			try
			{
				n.HitEffect(hd, dmg);
			}
			catch (Exception e)
			{
				while (e.InnerException != null) e = e.InnerException;
				ret = "threw " + e.GetType().Name;
			}
			return ret + " | " + string.Join(" | ", H.Trace.ToArray()) + " || " + Snapshot();
		}

		// Every literal in turn (job J of N takes the ids J mod N): up to 70 of the cases that pass it run again with it changed; one must differ from native.
		static int Mutate(int rounds, int job, int jobs)
		{
			var seeds = new Dictionary<int, List<ulong>>(); var counts = new Dictionary<int, int[]>();
			for (int round = 0; round < rounds * jobs; round++)
			{
				ulong seed = (ulong)round * 0xD1342543DE82EF95UL + 12345UL;
				H.Seen.Clear();
				Run(seed, false, out int ct);
				int life = H.CaseLife;
				foreach (int id in H.Seen)
				{
					if (id % jobs != job - 1 || Ids != null && Array.IndexOf(Ids, id) < 0) continue;
					List<ulong> l;
					if (!seeds.TryGetValue(id, out l)) seeds[id] = l = new List<ulong>();
					// Up to 30 cases on the boundary of a type or life test go first, then 40 others.
					int v;
					bool edge = H.Val.TryGetValue(id, out v) && (v == 0 ? life == 0 || life == 1 : Math.Abs(ct - v) <= 1);
					int[] c;
					if (!counts.TryGetValue(id, out c)) counts[id] = c = new int[2];
					if (edge ? c[0]++ < 30 : c[1]++ < 40) { if (edge) l.Insert(0, seed); else l.Add(seed); }
				}
			}
			string[] names = System.IO.File.ReadAllLines("../mutants.txt");
			int total = 0, killed = 0, unseen = 0;
			for (int id = job - 1; id < names.Length; id += jobs)
			{
				if (Ids != null && Array.IndexOf(Ids, id) < 0) continue;
				total++;
				List<ulong> l;
				if (!seeds.TryGetValue(id, out l)) { unseen++; Console.WriteLine("SURVIVED unreached line " + names[id] + " #" + id); continue; }
				bool dead = false;
				foreach (ulong seed in l)
				{
					string b = Run(seed, true, out _);
					H.Active = id;
					string a = Run(seed, false, out _);
					H.Active = -1;
					if (a != b) { dead = true; break; }
				}
				if (dead) killed++; else Console.WriteLine("SURVIVED line " + names[id] + " (" + l.Count + " cases) #" + id);
			}
			Console.WriteLine("MUTANTS " + total + " killed " + killed + " unreached " + unseen);
			return 0;
		}

		public static int Go()
		{
			if (!Terraria.PortDiag.NpcHitBridge.Live) { Console.WriteLine("native path not live"); return 2; }
			long cases = 0, mismatches = 0;
			int job = int.Parse(Environment.GetEnvironmentVariable("NPC_HIT_JOB") ?? "1"), jobs = int.Parse(Environment.GetEnvironmentVariable("NPC_HIT_JOBS") ?? "1");
			_s += (ulong)job * 0x9E3779B97F4A7C15UL;
			int rounds = int.Parse(Environment.GetEnvironmentVariable("NPC_HIT_ROUNDS") ?? "30000") / jobs;
			if (Environment.GetEnvironmentVariable("NPC_HIT_MUTATE") == "1") return Mutate(rounds, job, jobs);
			for (int round = 0; round < rounds; round++)
			{
				ulong seed = R();
				string a = Run(seed, false, out int type), b = Run(seed, true, out _);
				cases++;
				if (a != b && mismatches++ < 6)
				{
					int at = 0; while (at < a.Length && at < b.Length && a[at] == b[at]) at++;
					int from = Math.Max(0, at - 300);
					Console.WriteLine("MISMATCH type " + type + " round " + round + " at " + at + "\n  managed ..." + a.Substring(from, Math.Min(600, a.Length - from)) + "\n  native  ..." + b.Substring(from, Math.Min(600, b.Length - from)));
				}
			}
			Console.WriteLine("native calls " + Terraria.PortDiag.NpcHitBridge.Calls + " declined " + Terraria.PortDiag.NpcHitBridge.Declined);
			Console.WriteLine("DONE cases " + cases + " mismatches " + mismatches);
			return mismatches == 0 ? 0 : 1;
		}
	}

	public static class EntryPoint { public static int Main() { return Program.Go(); } }
}
