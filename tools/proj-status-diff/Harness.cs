// Plan 72, 10b-9e: differential harness for the native Projectile.StatusPlayer, StatusPvP and SelfHurtPlayers. tools/proj-status-diff.sh
// pastes the pristine method text in at the #include lines (StatusPvP, StatusPlayer, ApplyBuffTo, SelfHurtPlayers, IsDamageDodgeable and
// Main.DamageVar) and the rewriter's hook statements at the head of the three methods; the real csharp/common/PortDiag/ProjStatusBridge.cs
// is compiled in. Each case runs the managed body (H.Native false) and the native one (H.Native true) from the same random stream and
// player state and compares the trace: every Main.rand draw, AddBuff, Colliding, CanHitWithMeleeWeapon, Hurt (with its death reason),
// the achievement, and the final direction, trapDebuffSource and dead.
using System;
using System.Collections.Generic;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.DataStructures;
using Terraria.GameContent.Achievements;
using Terraria.ID;
using Terraria.Testing;

namespace Microsoft.Xna.Framework
{
	public struct Vector2
	{
		public float X, Y;
		public Vector2(float x, float y) { X = x; Y = y; }
	}
	public struct Rectangle
	{
		public int X, Y, Width, Height;
		public Rectangle(int x, int y, int w, int h) { X = x; Y = y; Width = w; Height = h; }
		public override string ToString() => X + "," + Y + "," + Width + "," + Height;
	}
}

namespace Terraria.PortDiag
{
	internal static class PortDiagEnv { public static readonly bool RustLive = true; }
}

namespace Terraria.Testing
{
	public static class DebugOptions { public static bool NoDamageVar; }
}

namespace Terraria.ID
{
	public static class ProjectileID
	{
		public static class Sets
		{
			public static bool[] IsAWhip = new bool[1300];
			public static int?[] FixedSelfDamageForPlayers = new int?[1300];
			public static bool[] IsAGravestone = new bool[1300];
		}
	}
}

namespace Terraria.DataStructures
{
	public class PlayerDeathReason
	{
		public string Desc;
		public static PlayerDeathReason ByProjectile(int playerIndex, int projectileIndex) => new PlayerDeathReason { Desc = "proj(" + playerIndex + "," + projectileIndex + ")" };
	}
}

namespace Terraria.GameContent.Achievements
{
	public static class AchievementsHelper
	{
		public static void HandleSpecialEvent(Player player, int eventID) => H.T("ach " + player.whoAmI + " " + eventID);
	}
}

namespace Terraria
{
	public static class H
	{
		public static bool Native;
		public static List<string> Trace = new List<string>();
		public static void T(string s) => Trace.Add(s);
	}

	public class UnifiedRandom
	{
		public int Mode; public ulong State;
		public UnifiedRandom(int mode, ulong seed) { Mode = mode; State = seed * 6364136223846793005UL + 1442695040888963407UL; }
		private ulong Step() { State = State * 6364136223846793005UL + 1442695040888963407UL; return State >> 33; }
		private int Pick(int lo, int hi)
		{
			int v;
			if (hi <= lo) v = lo;
			else if (Mode == 0) v = lo;
			else if (Mode == 1) v = hi - 1;
			else v = lo + (int)(Step() % (ulong)(hi - lo));
			H.T("rand " + lo + "," + hi + "=" + v);
			return v;
		}
		public int Next(int max) => Pick(0, max);
		public int Next(int min, int max) => Pick(min, max);
		public float NextFloat()
		{
			float f = Mode == 0 ? 0f : Mode == 1 ? 0.99999994f : (float)((Step() & 0xFFFFFF) / 16777216.0);
			H.T("float " + f.ToString("R"));
			return f;
		}
	}

	public class Entity
	{
		public int whoAmI;
		public bool active;
		public Vector2 Center;
	}

	public class Player : Entity
	{
		public bool creativeGodMode, frozen, deadMansSweater, frostBurn, magmaStone, dead, immune, trapDebuffSource;
		public byte meleeEnchant;
		public float luck;
		public double HurtResult; public bool DieOnHurt;
		public Rectangle Hitbox => new Rectangle((int)Center.X - 10, (int)Center.Y - 21, 20, 42);
		public void AddBuff(int type, int time, bool fromNetPvP = false) => H.T("buff p" + whoAmI + " " + type + " " + time + " " + fromNetPvP);
		public double Hurt(PlayerDeathReason damageSource, int Damage, int hitDirection, bool pvp = false, bool quiet = false, bool Crit = false, int cooldownCounter = -1, bool dodgeable = true)
		{
			H.T("hurt p" + whoAmI + " " + damageSource.Desc + " " + Damage + " " + hitDirection + " " + pvp + " " + quiet + " " + Crit + " " + cooldownCounter + " " + dodgeable);
			if (DieOnHurt) dead = true;
			return HurtResult;
		}
	}

	public partial class Main
	{
		public static UnifiedRandom rand;
		public static bool expertMode, remixWorld;
		public static int myPlayer;
		public static Player[] player = new Player[256];
		public static Player LocalPlayer => player[myPlayer];
#include_damagevar
	}

	public partial class Projectile : Entity
	{
		public int type, owner, damage, direction;
		public bool hostile, trap, melee, ranged, noEnchantments, ownerHitCheck;
		public float[] ai = new float[3];
		public bool CanHitResult, CollidingResult;
		public Rectangle Hitbox => new Rectangle((int)Center.X - 8, (int)Center.Y - 8, 16, 16);
		public bool CanHitWithMeleeWeapon(Entity ent) { H.T("canhit " + ent.whoAmI); return CanHitResult; }
		public bool Colliding(Rectangle myRect, Rectangle targetRect) { H.T("colliding " + myRect + " " + targetRect); return CollidingResult; }
#include_methods
	}

	public static class Program
	{
		static ulong _s = 88172645463325252UL;
		static ulong R() { _s ^= _s << 13; _s ^= _s >> 7; _s ^= _s << 17; return _s; }
		static bool B(int oneIn) => R() % (ulong)oneIn == 0;

		struct Setup
		{
			public int Type, Owner, Damage, Target, Local, Mode; public ulong Seed;
			public bool Hostile, Trap, Melee, Ranged, NoEnch, OwnerHitCheck, Expert, Remix, CanHit, Colliding, NoDamageVar;
			public byte Enchant; public float Ai0;
			public bool[] PlayerBits; public float Luck, LocalX, ProjX; public double HurtResult; public bool DieOnHurt;
			public bool Whip, Grave; public int? Fixed;
		}

		static Setup Make(int type)
		{
			var s = new Setup
			{
				Type = type, Owner = (int)(R() % 4), Damage = B(8) ? 9999 : (int)(R() % 400), Target = (int)(R() % 4), Local = (int)(R() % 4), Mode = (int)(R() % 3), Seed = R(),
				Hostile = B(2), Trap = B(3), Melee = B(2), Ranged = B(3), NoEnch = B(4), OwnerHitCheck = B(3), Expert = B(2), Remix = B(4), CanHit = !B(4), Colliding = !B(4), NoDamageVar = B(16),
				Enchant = (byte)(R() % 10), Ai0 = (float)(R() % 6) - 1f,
				PlayerBits = new bool[4 * 9], Luck = B(3) ? 0f : ((float)(R() % 2001) / 1000f - 1f), LocalX = (float)(R() % 200), ProjX = (float)(R() % 200),
				HurtResult = B(3) ? 0.0 : (double)(R() % 300), DieOnHurt = B(3), Whip = B(5), Grave = B(6), Fixed = B(4) ? (int?)(int)(R() % 500) : null,
			};
			if (B(10)) s.ProjX = s.LocalX;
			if (B(4)) s.Owner = 255;
			for (int i = 0; i < s.PlayerBits.Length; i++) s.PlayerBits[i] = B(i % 9 == 4 ? 2 : 4);
			return s;
		}

		static Projectile Apply(Setup s)
		{
			H.Trace.Clear();
			Main.rand = new UnifiedRandom(s.Mode, s.Seed);
			Main.expertMode = s.Expert; Main.remixWorld = s.Remix; Main.myPlayer = s.Local;
			Terraria.Testing.DebugOptions.NoDamageVar = s.NoDamageVar;
			for (int i = 0; i < 256; i++) Main.player[i] = new Player { whoAmI = i };
			for (int i = 0; i < 4; i++)
			{
				Player p = Main.player[i]; bool[] b = s.PlayerBits; int o = i * 9;
				p.creativeGodMode = b[o] && b[o + 1]; p.frozen = b[o + 1]; p.deadMansSweater = b[o + 2]; p.frostBurn = b[o + 3]; p.active = !b[o + 4] || b[o + 5]; p.magmaStone = b[o + 5];
				p.dead = b[o + 6] && b[o + 7]; p.immune = b[o + 7] && b[o + 8]; p.meleeEnchant = s.Enchant;
				p.luck = s.Luck; p.Center = new Vector2(s.LocalX, 50f); p.HurtResult = s.HurtResult; p.DieOnHurt = s.DieOnHurt;
			}
			ProjectileID.Sets.IsAWhip[s.Type] = s.Whip; ProjectileID.Sets.IsAGravestone[s.Type] = s.Grave; ProjectileID.Sets.FixedSelfDamageForPlayers[s.Type] = s.Fixed;
			var pr = new Projectile
			{
				type = s.Type, owner = s.Owner, damage = s.Damage, hostile = s.Hostile, trap = s.Trap, melee = s.Melee, ranged = s.Ranged, noEnchantments = s.NoEnch,
				ownerHitCheck = s.OwnerHitCheck, whoAmI = 77, direction = 5, Center = new Vector2(s.ProjX, 60f), CanHitResult = s.CanHit, CollidingResult = s.Colliding,
			};
			pr.ai[0] = s.Ai0;
			return pr;
		}

		static string Run(Setup s, int method, bool native)
		{
			H.Native = native;
			Projectile pr = Apply(s);
			if (method == 0) pr.StatusPlayer(Main.player[s.Target]);
			else if (method == 1) pr.StatusPvP(s.Target);
			else pr.SelfHurtPlayers();
			Player lp = Main.LocalPlayer;
			H.T("end dir " + pr.direction + " trapsrc " + lp.trapDebuffSource + " dead " + lp.dead);
			return string.Join(" | ", H.Trace);
		}

		public static int Run()
		{
			if (!Terraria.PortDiag.ProjStatusBridge.Live) { Console.WriteLine("native path not live"); return 2; }
			long cases = 0, mismatches = 0, nonEmpty = 0;
			string[] names = { "StatusPlayer", "StatusPvP", "SelfHurtPlayers" };
			for (int round = 0; round < 120; round++)
				for (int type = 0; type < 1200; type++)
					for (int method = 0; method < 3; method++)
					{
						Setup s = Make(type);
						string a = Run(s, method, false), b = Run(s, method, true);
						cases++;
						if (a.Contains("buff") || a.Contains("hurt")) nonEmpty++;
						if (a != b)
						{
							if (mismatches++ < 10) Console.WriteLine("MISMATCH " + names[method] + " type " + type + " round " + round + "\n  managed " + a + "\n  native  " + b);
						}
					}
			Console.WriteLine("calls native: player " + Terraria.PortDiag.ProjStatusBridge.CallsPlayer + " pvp " + Terraria.PortDiag.ProjStatusBridge.CallsPvP + " selfhurt " + Terraria.PortDiag.ProjStatusBridge.CallsSelfHurt);
			Console.WriteLine("DONE cases " + cases + " with a buff or hurt " + nonEmpty + " mismatches " + mismatches);
			return mismatches == 0 ? 0 : 1;
		}
	}
	public static class EntryPoint { public static int Main() => Program.Run(); }
}
