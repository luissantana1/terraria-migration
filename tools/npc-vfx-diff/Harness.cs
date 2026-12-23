// Plan 72, 10b-10c/d: differential harness for the native NPC per-tick effects and NPCLoot (NpcVfxBridge.cs, npc_vfx). tools/npc-vfx-diff.sh
// pastes the pristine methods into the stubs below. The stubs are those of tools/npc-hit-diff/Harness.cs plus lights, particles, portals, the
// bestiary and the loot helpers (which trace, draw from Main.rand and change the flags NPCLoot reads again). Each case runs one method managed
// and native from the same state and compares every draw, spawn, sound, light and managed call and the final state.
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
using Terraria.Chat;
using Terraria.Localization;
using Terraria.GameContent;
using Terraria.GameContent.Achievements;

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
	public static class BirthdayParty { public static bool PartyIsUp; }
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
		public static readonly short Count = 697;
		public static class Sets
		{
#include_sets
			public static float[] StatueSpawnedDropRarity;
			public static bool[] NoEarlymodeLootWhenSpawnedFromStatue = Terraria.H.Set(480, 82, 86, 170, 180, 171);
		}
	}
}

namespace Terraria.GameContent.Drawing
{
	public enum ParticleOrchestraType { None, ShimmerArrow, BlueLightningSmall, RedLightningSmall, BlackLightningSmall }
	public struct ParticleOrchestraSettings { public Vector2 PositionInWorld, MovementVector; public int UniqueInfoPiece; }
	public static class ParticleOrchestrator
	{
		public static void RequestParticleSpawn(bool clientOnly, ParticleOrchestraType type, ParticleOrchestraSettings s, int? overrideInvokingPlayerIndex = null)
		{
			Terraria.H.T("particle " + clientOnly + " " + type + " " + Terraria.H.F(s.PositionInWorld.X) + "," + Terraria.H.F(s.PositionInWorld.Y) + " " + Terraria.H.F(s.MovementVector.X) + "," + Terraria.H.F(s.MovementVector.Y) + " " + s.UniqueInfoPiece);
		}
	}
}

namespace Terraria.Chat
{
	public static class ChatHelper { public static void BroadcastChatMessage(Terraria.Localization.NetworkText t, Color c) { Terraria.H.T("chat " + t.Key + " " + c.PackedValue); } }
}
namespace Terraria.Chat
{
	public static class ChatColors { public static readonly Color World = new Color(50, 255, 130); }
}
namespace Terraria.Localization
{
	public class NetworkText { public string Key; public static NetworkText FromKey(string k) { return new NetworkText { Key = k }; } }
	public class LocalizedText { public string Key; }
}
namespace Terraria.GameContent.Achievements
{
	public static class AchievementsHelper { public static void NotifyProgressionEvent(int id) { Terraria.H.T("progression " + id); } }
}
namespace Terraria.GameContent
{
	public class SpecialSeedFeatures { public static bool Mechdusa; }
	public static class PortalHelper
	{
#include_portal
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
		public static bool Native, Client, Full, Throw;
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
		public ulong State; public int Zero;
		public UnifiedRandom(ulong seed) { State = seed * 6364136223846793005UL + 1442695040888963407UL; }
		private ulong Step() { State = State * 6364136223846793005UL + 1442695040888963407UL; return State >> 11; }
		public int Next(int max) { ulong s = Step(); int v = max <= 0 ? 0 : max >= 30 && Zero != 0 && (s >> 40) % 3 != 0 ? (int)(s % 3) : (int)(s % (ulong)max); H.T("rand " + max + "=" + v); return v; }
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
		public static int FindClosest(Vector2 p, int w, int h) { H.T("closest " + H.F(p.X) + "," + H.F(p.Y) + " " + w + "x" + h); return (int)p.X % 3; }
		public Vector2 position; public int width = 20, height = 42;
		public Vector2 Center { get { return new Vector2(position.X + (float)width / 2f, position.Y + (float)height / 2f); } }
	}

	public static class Lang { public static Terraria.Localization.LocalizedText[] misc = MakeMisc(); static Terraria.Localization.LocalizedText[] MakeMisc() { var r = new Terraria.Localization.LocalizedText[201]; for (int i = 0; i < 201; i++) r[i] = new Terraria.Localization.LocalizedText { Key = "misc" + i }; return r; } }
	public static class Lighting
	{
		public static void AddLight(int i, int j, float r, float g, float b) { H.T("light " + i + "," + j + " " + H.F(r) + "," + H.F(g) + "," + H.F(b)); if (H.Throw) throw new InvalidOperationException(); }
		public static void AddLight(Vector2 p, float r, float g, float b) { H.T("lightat " + H.F(p.X) + "," + H.F(p.Y) + " " + H.F(r) + "," + H.F(g) + "," + H.F(b)); }
		public static Color Answer;
		public static Color GetColor(int x, int y) { H.T("getcolor " + x + "," + y); return Answer; }
	}
	public class Kills { public void RegisterKill(NPC n) { H.T("registerkill " + n.whoAmI); } }
	public class Bestiary { public Kills Kills = new Kills(); }
	public static class WorldGen
	{
		public static class Skyblock { public static bool lowTiles, noAltars, noDungeon, noTemple, noHellforge; }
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
#include_projectile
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
		public Vector2 position, velocity; public float scale, rotation; public int type, alpha, timeLeft; public bool active, sticky = true;
		static int _next;
		public static void Reset() { _next = 0; for (int i = 0; i <= 600; i++) Main.gore[i] = new Gore(); }
		public static int NewGore(Vector2 Position, Vector2 Velocity, int Type, float Scale = 1f)
		{
			H.T("newgore " + H.F(Position.X) + "," + H.F(Position.Y) + " v" + H.F(Velocity.X) + "," + H.F(Velocity.Y) + " t" + Type + " sc" + H.F(Scale));
			if (!H.Client || _next >= 590) return 600;
			int i = _next++;
			Gore g = Main.gore[i];
			g.active = true; g.sticky = true; g.type = Type; g.scale = Scale; g.position = Position; g.rotation = 0f; g.alpha = 0; g.timeLeft = 600;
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
		public static bool dayTime, bloodMoon, hardMode, isThereAWorldSurface, onlyShimmerOceanWorlds, moreLightningSeed, noLightningSeed; public static int moonPhase; public static byte mouseTextColor;
		public static double time, worldSurface, timeForVisualEffects; public static Bestiary BestiaryTracker = new Bestiary();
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
		public bool canDisplayBuffs, markedByEelWhip, blueLightning, redLightning, markedByScytheWhip, poisoned, venom, chlorophyteSpore, potentAcid, bleeding, hemorrhage, shadowFlame, onFire, onFire2, onFire3,
			betsysCurse, oiled, dryadWard, dryadBane, loveStruck, stinky, dripping, tipsy, drippingSlime, drippingSparkleSlime, onFrostBurn, onFrostBurn2, shimmering, justHit, ForcePartyHatOn, SpawnedFromStatue, interacted, credit;
		public float shimmerTransparency, teleportTime; public int teleportStyle, lastPortalColorIndex, townNpcVariationIndex; public Vector2 netOffset;
		public static bool downedBoss3, downedMechBoss1, downedMechBoss2, downedMechBoss3;
		public static bool AnyNPCs(int t) { bool any = false; for (int i = 0; i < 200; i++) any |= Main.npc[i].active && Main.npc[i].type == t; return any; }
		public bool AnyInteractions() { H.T("anyinteractions"); return interacted; }
		public bool GetWereThereAnyInteractions() { H.T("werethere"); return interacted; }
		public bool IsNPCValidForBestiaryKillCredit() { H.T("credit " + type); return credit; }
		private void GetShimmered() { H.T("getshimmered " + H.F(position.X) + "," + H.F(position.Y) + " " + H.F(shimmerTransparency)); switch (Main.rand.Next(4)) { case 0: Transform(type + 1); netOffset = new Vector2(1.7f, -0.3f); break; case 1: active = false; break; case 2: shimmerTransparency = 0.89f; break; } }
		private void Loot(string s) { H.T(s + " " + type + " " + Main.rand.Next(50)); }
		private void Loot(string s, Player p) { H.T(s + " " + type + " p" + Array.IndexOf(Main.player, p) + " " + Main.rand.Next(50)); }
		private void CountKillForAchievements() { Loot("killach"); }
		private void CountKillForBannersAndDropThem() { Loot("banners"); }
		private void DoDeathEvents_BeforeLoot(Player p) { Loot("before", p); }
		private void NPCLoot_DropItems(Player p) { Loot("items", p); if (H.Throw) throw new InvalidOperationException(); }
		private void DoDeathEvents(Player p) { Loot("deathevents", p); switch (Main.rand.Next(4)) { case 0: downedMechBoss1 = downedMechBoss2 = downedMechBoss3 = true; break; case 1: Main.hardMode = true; downedMechBoss2 = true; break; } }
		private void NPCLoot_DropAltar() { Loot("altar"); }
		private void NPCLoot_DropDungeonStuff() { Loot("dungeon"); }
		private void NPCLoot_DropHellforge() { Loot("hellforge"); }
		private void NPCLoot_DropLihzahrdStuff() { Loot("lihzahrd"); }
		private void NPCLoot_DropTempleTraps() { Loot("traps"); }
		private void NPCLoot_DropMoney(Player p) { Loot("money", p); }
		private void NPCLoot_DropHeals(Player p) { Loot("heals", p); }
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
		public void RunMethod(int m) { switch (m) { case 0: UpdateNPC_BuffApplyVFX(); break; case 1: UpdateNPC_TeleportVisuals(); break; case 2: UpdateNPC_CritterSounds(); break; case 3: UpdateNPC_CastLights(); break; case 4: IdleSounds(); break; case 5: UpdateAltTexture(); break; case 6: NPCLoot(); break; } }
	}

	public static class Program
	{
		static ulong _s = 88172645463325252UL;
		static ulong R() { _s ^= _s << 13; _s ^= _s >> 7; _s ^= _s << 17; return _s; }
		static int N(int n) { return (int)(R() % (ulong)n); }
		static float Fl(int range) { return (N(range * 64) - range * 32) / 32f; }

		// The types each method tests.
		static readonly int[] Critter = { 611, 689, 602, 603, 362, 363, 364, 365, 361, 445, 687, 74, 297, 298, 442, 671, 672, 673, 674, 675, 300, 447, 610 };
		static readonly int[] Lights = { 442, 443, 444, 445, 446, 447, 448, 539, 592, 593, 601, 605, 613, 627, 160, 160, 209, 209, 44, 254, 255, 256, 257, 258, 259, 260, 261, 634, 635 };
		static readonly int[] Idle = { 239, 240, 62, 156, 177, 226, 153, 63, 64, 103, 198, 199, 170, 180, 171, 250, 580, 582, 581, 508, 509, 494, 467, 468, 288, 524, 525, 526, 527, 496, 497, 389, 471, 482, 388, 520, 477, 258, 252, 469, 253, 82, 498, 499, 500, 501, 502, 503, 504, 505, 506, 391 };
		static readonly int[] Alt = { 441, 453, 633, 633, 17 };
		static readonly int[] Loot = { 31, 294, 296, 295, 32, 32, 34, 71, 693, 694, 125, 126, 127, 134, 125, 126, 127, 134, 4, 14, 13, 15, 266, 35, 262, 245, 480, 82, 86, 170, 180, 171, 73, 24, 696, 697, 698 };
		static readonly int[][] Lists = { new[] { 1 }, new[] { 1 }, Critter, Lights, Idle, Alt, Loot };

		static string Snapshot()
		{
			var sb = new StringBuilder();
			for (int i = 0; i <= 6000; i++)
			{
				Dust d = Main.dust[i];
				if (!d.active && i != 6000 && i != 5999) continue;
				sb.Append(i).Append(':').Append(H.F(d.position.X)).Append(',').Append(H.F(d.position.Y)).Append(' ').Append(H.F(d.velocity.X)).Append(',').Append(H.F(d.velocity.Y))
					.Append(' ').Append(H.F(d.scale)).Append(' ').Append(H.F(d.fadeIn)).Append(' ').Append(H.F(d.rotation)).Append(' ').Append(d.noGravity ? 'g' : '-').Append(d.noLight ? 'l' : '-')
					.Append(' ').Append(d.color.PackedValue.ToString("x")).Append(d.customData == null ? "" : "cd" + d.customData).Append(" a").Append(d.alpha).Append(" t").Append(d.type).Append(';');
			}
			for (int i = 0; i <= 600; i++)
			{
				Gore g = Main.gore[i];
				if (!g.active && i != 600) continue;
				sb.Append('G').Append(i).Append(':').Append(H.F(g.position.X)).Append(',').Append(H.F(g.position.Y)).Append(' ').Append(H.F(g.velocity.X)).Append(',').Append(H.F(g.velocity.Y))
					.Append(' ').Append(H.F(g.rotation)).Append(' ').Append(H.F(g.scale)).Append(" t").Append(g.type).Append(" a").Append(g.alpha).Append(" l").Append(g.timeLeft).Append(g.sticky).Append(';');
			}
			for (int i = 0; i < 201; i++)
			{
				NPC n = Main.npc[i];
				sb.Append('N').Append(i).Append(':').Append(n.type).Append(' ').Append(n.life).Append('/').Append(n.lifeMax).Append(' ').Append(H.F(n.position.X)).Append(',').Append(H.F(n.position.Y))
					.Append(' ').Append(H.F(n.ai[0])).Append(',').Append(H.F(n.ai[1])).Append(',').Append(H.F(n.ai[2])).Append(',').Append(H.F(n.ai[3])).Append(' ').Append(n.netUpdate ? 'u' : '-')
					.Append(' ').Append(H.F(n.velocity.X)).Append(',').Append(H.F(n.velocity.Y)).Append(' ').Append(H.F(n.localAI[0])).Append(',').Append(H.F(n.localAI[1])).Append(' ').Append(H.F(n.shimmerTransparency)).Append(',').Append(H.F(n.teleportTime)).Append(',').Append(n.altTexture).Append(n.active ? 'A' : '-').Append(';');
			}
			if (Main.tile != null)
				foreach (Tile t in Main.tile) if (t != null) sb.Append(t.liquid).Append(t.lav ? 'l' : '-').Append(t.hon ? 'h' : '-');
			sb.Append(" slime ").Append(NPC.unlockedSlimePurpleSpawn);
			return sb.ToString();
		}

		// NPC_VFX_TYPES (comma list): only these types, with the boundary lives more often; NPC_VFX_IDS: only these mutants; NPC_VFX_METHOD (0-6): only this method.
		static readonly int[] Focus = Ints("NPC_VFX_TYPES"), Ids = Ints("NPC_VFX_IDS"), Method = Ints("NPC_VFX_METHOD");
		static int[] Ints(string name) { string v = Environment.GetEnvironmentVariable(name); return string.IsNullOrEmpty(v) ? null : Array.ConvertAll(v.Split(','), int.Parse); }

		// Method 0 (the buff effects, 22 blocks) gets half the cases.
		static string Run(ulong seed, bool native, out int type)
		{
			ulong keep = _s; _s = seed | 1;
			int m = N(2) == 0 ? 0 : 1 + N(6); if (Method != null) m = Method[0];
			H.Native = native; H.Client = N(4) != 0; H.Throw = N(60) == 0;
			// Small odds make the 1-in-900 draws reachable: Main.rand.Next answers 0 more often.
			Main.rand = new UnifiedRandom(R()) { Zero = N(3) };
			Main.netMode = N(3);
			Dust.Reset(); Gore.Reset();
			int me = N(200);
			for (int i = 0; i < 201; i++) Main.npc[i] = new NPC { whoAmI = i, active = N(3) != 0, type = N(3) == 0 ? 125 + N(3) : N(4) == 0 ? 134 : N(690) };
			if (N(2) == 0) { int keepType = N(3) == 0 ? -1 : 125 + N(4); if (keepType == 128) keepType = 134; for (int i = 0; i < 201; i++) if (Main.npc[i].type != keepType) Main.npc[i].active = false; }
			NPC n = Main.npc[me];
			n.active = true;
			n.type = N(6) == 0 ? N(697) : Lists[m][N(Lists[m].Length)] + (N(6) == 0 ? N(3) - 1 : 0);
			if (Focus != null) n.type = Focus[N(Focus.Length)];
			type = m * 1000 + n.type;
			H.CaseLife = -1;
			n.width = 4 + N(200); n.height = 4 + N(200);
			n.position = new Vector2(1000f + Fl(120) + N(100) / 100f, 1000f + Fl(120) + N(100) / 100f);
			if (N(8) == 0) n.position = new Vector2(-n.position.X, n.position.Y);
			n.velocity = new Vector2(N(5) == 0 ? 0f : N(3) == 0 ? (N(40) - 20) / 20f : Fl(8), Fl(8));
			n.netOffset = N(2) == 0 ? Vector2.Zero : new Vector2(Fl(20) + N(100) / 100f, Fl(20) + N(100) / 100f);
			n.canDisplayBuffs = N(20) != 0;
			// One to four buffs at a time, so a case reaches the late blocks with few dusts.
			for (int k = 1 + N(4); k > 0; k--)
				switch (N(28))
				{
				case 0: n.markedByEelWhip = true; break; case 1: n.blueLightning = true; break; case 2: n.redLightning = true; break; case 3: n.markedByScytheWhip = true; break;
				case 4: n.poisoned = true; break; case 5: n.venom = true; break; case 6: n.chlorophyteSpore = true; break; case 7: n.potentAcid = true; break; case 8: n.bleeding = true; break;
				case 9: n.hemorrhage = true; break; case 10: n.shadowFlame = true; break; case 11: n.onFire = true; break; case 12: n.onFire2 = true; break; case 13: n.onFire3 = true; break;
				case 14: n.daybreak = true; break; case 15: n.betsysCurse = true; break; case 16: n.oiled = true; break; case 17: n.dryadWard = true; break; case 18: n.dryadBane = true; break;
				case 19: n.loveStruck = true; break; case 20: n.stinky = true; break; case 21: n.dripping = true; break; case 22: n.tipsy = true; break; case 23: n.drippingSlime = true; break;
				case 24: n.drippingSparkleSlime = true; break; case 25: n.onFrostBurn = true; break; case 26: n.onFrostBurn2 = true; break; default: n.shimmering = true; break;
				}
			n.shimmerTransparency = N(3) == 0 ? 0f : N(3) == 0 ? N(120) / 1000f : N(2) == 0 ? 0.88f + N(130) / 1000f : N(100) / 100f;
			if (m == 4 && N(6) != 0) n.shimmerTransparency = 0f;
			n.justHit = N(2) == 0; n.buffImmune[353] = N(2) == 0;
			n.teleportTime = N(8) == 0 ? 0f : N(4) == 0 ? N(40) / 1000f : N(110) / 100f;
			n.teleportStyle = N(6) == 0 ? N(14) : new[] { 0, 4, 12, 13 }[N(4)];
			n.lastPortalColorIndex = N(4) == 0 ? N(512) : N(8);
			n.townNpcVariationIndex = N(3); n.altTexture = N(3); n.townNPC = N(8) != 0; n.ForcePartyHatOn = N(5) == 0; n.wet = N(2) == 0;
			n.ai[0] = N(2) == 0 ? 12f : N(14); n.localAI[3] = N(3);
			n.SpawnedFromStatue = N(2) == 0; n.interacted = N(3) != 0; n.credit = N(3) != 0;
			NPCID.Sets.StatueSpawnedDropRarity = new float[697]; for (int i = 0; i < 697; i++) NPCID.Sets.StatueSpawnedDropRarity[i] = i % 3 == 0 ? -1f : i % 3 == 1 ? 0.05f : 0.6f;
			Main.dayTime = N(2) == 0; Main.bloodMoon = N(3) == 0; Main.moonPhase = N(3); Main.time = N(4) == 0 ? 17999.0 + N(3) : N(36000);
			Main.worldSurface = 55.0 + N(20); Main.mouseTextColor = (byte)(190 + N(66)); Main.timeForVisualEffects = N(216000);
			BirthdayParty.PartyIsUp = N(2) == 0; Main.hardMode = N(2) == 0; Main.isThereAWorldSurface = N(4) != 0; Main.onlyShimmerOceanWorlds = N(4) == 0; Main.getGoodWorld = N(4) == 0;
			NPC.downedBoss3 = N(2) == 0; NPC.downedMechBoss1 = N(3) != 0; NPC.downedMechBoss2 = N(2) != 0; NPC.downedMechBoss3 = N(3) != 0; Terraria.GameContent.SpecialSeedFeatures.Mechdusa = N(3) != 0;
			WorldGen.Skyblock.noAltars = N(3) != 0; WorldGen.Skyblock.noDungeon = N(3) != 0; WorldGen.Skyblock.noTemple = N(3) != 0; WorldGen.Skyblock.noHellforge = N(3) != 0; WorldGen.Skyblock.lowTiles = N(3) != 0;
			Lighting.Answer = N(4) == 0 ? new Color(19 + N(3), 19 + N(3), 19 + N(3)) : new Color(N(256), N(256), N(256));
			for (int k = 0; k < 3; k++) Main.player[k] = new Player { position = new Vector2(1000f + Fl(300), 1000f + Fl(300)) };
			Main.tile = null;
			_s = keep;
			H.Trace.Clear();
			string ret = "";
			try
			{
				n.RunMethod(m);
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
					bool edge = H.Val.TryGetValue(id, out v) && (v == 0 ? life == 0 || life == 1 : Math.Abs(ct % 1000 - v) <= 1);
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
			if (!Terraria.PortDiag.NpcVfxBridge.Live) { Console.WriteLine("native path not live"); return 2; }
			long cases = 0, mismatches = 0; long[] per = new long[7];
			int job = int.Parse(Environment.GetEnvironmentVariable("NPC_VFX_JOB") ?? "1"), jobs = int.Parse(Environment.GetEnvironmentVariable("NPC_VFX_JOBS") ?? "1");
			_s += (ulong)job * 0x9E3779B97F4A7C15UL;
			int rounds = int.Parse(Environment.GetEnvironmentVariable("NPC_VFX_ROUNDS") ?? "60000") / jobs;
			if (Environment.GetEnvironmentVariable("NPC_VFX_MUTATE") == "1") return Mutate(rounds, job, jobs);
			for (int round = 0; round < rounds; round++)
			{
				ulong seed = R();
				string a = Run(seed, false, out int type), b = Run(seed, true, out _);
				cases++; per[type / 1000]++;
				if (a != b && mismatches++ < 6)
				{
					int at = 0; while (at < a.Length && at < b.Length && a[at] == b[at]) at++;
					int from = Math.Max(0, at - 300);
					Console.WriteLine("MISMATCH type " + type + " round " + round + " at " + at + "\n  managed ..." + a.Substring(from, Math.Min(600, a.Length - from)) + "\n  native  ..." + b.Substring(from, Math.Min(600, b.Length - from)));
				}
			}
			Console.WriteLine("native calls " + Terraria.PortDiag.NpcVfxBridge.Calls );
			Console.WriteLine("native per method " + string.Join(" ", per));
			Console.WriteLine("DONE cases " + cases + " mismatches " + mismatches);
			return mismatches == 0 ? 0 : 1;
		}
	}

	public static class EntryPoint { public static int Main() { return Program.Go(); } }
}
