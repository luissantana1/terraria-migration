// Plan 72, 10b-9h2d: differential harness for the native player visuals. tools/player-visuals-diff.sh pastes the pristine methods
// (UpdateVisibleAccessories, ItemIsVisuallyIncompatible, UpdateVisibleAccessory, SetArmorEffectVisuals, ApplyArmorSoundAndDustChanges,
// ShouldDrawFootball, SetMatch) into the Player stub with the rewriter's hooks guarded by H.Native, and unit 58's managed glue (the hermes, football and
// mount-block code of PlayerUnit58Player.cs) as the reference of the glue entries; the real PlayerVisualsBridge.cs and the generated
// PlayerVisualFields.g.cs are compiled in against the game's Mono BCL and FNA.dll, and it runs on the game's Mono. Every case randomizes every field
// of a player (by reflection), runs the managed and the native path on two identical copies and compares every field, the trace of managed calls
// and every draw.
using System;
using System.Collections.Generic;
using System.Reflection;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.ID;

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
namespace Terraria
{
	public static class H { public static bool Native; public static List<string> Trace = new List<string>(); public static void T(string s) { Trace.Add(s); } }
	public class UnifiedRandom
	{
		public ulong State; public UnifiedRandom(ulong s) { State = s * 6364136223846793005UL + 1; }
		public int Next(int max) { State = State * 6364136223846793005UL + 1442695040888963407UL; int v = (int)((State >> 33) % (ulong)max); H.T("rand " + max + "=" + v); return v; }
	}
	public class Dust { public Vector2 velocity; public bool noLight; public static int NewDust(Vector2 Position, int Width, int Height, int Type, float SpeedX = 0f, float SpeedY = 0f, int Alpha = 0, Color newColor = default(Color), float Scale = 1f) { H.T("dust " + Position.X.ToString("R") + "," + Position.Y.ToString("R") + " " + Width + "x" + Height + " " + Type + " " + SpeedX.ToString("R") + "," + SpeedY.ToString("R") + " " + Alpha); Main.dust[0] = new Dust { velocity = new Vector2(1.25f, -0.5f) }; return 0; } }
	public static class Main { public static UnifiedRandom rand; public static Dust[] dust = new Dust[1]; public static float cameraX; public static bool hardMode; public static int maxTilesX = 100, maxTilesY = 100, myPlayer, netMode; public static bool[] tileRope = new bool[700]; }
	public static class WorldGen { public static bool crimson; }
	public class Item { public int type, stringColor, headSlot = -1, bodySlot = -1, legSlot = -1; public sbyte shieldSlot = -1, wingSlot = -1, handOnSlot = -1, handOffSlot = -1, backSlot = -1, frontSlot = -1, shoeSlot = -1, waistSlot = -1, neckSlot = -1, faceSlot = -1, balloonSlot = -1, beardSlot = -1; public byte dye; }
	public class Mount
	{
		public bool Active, canHover; public int Type, RunningGraceTime, FlyTime, BodyFrame, grounded; public float DashSpeed, RunSpeed;
		public bool CanHover() { H.T("canhover"); return canHover; }
		public void TryBeginningFlight(Player p, int state) { H.T("tryflight " + state); }
		public void UpdateFrame(Player p, int state, Vector2 velocity) { H.T("updateframe " + state + " " + velocity.X.ToString("R")); BodyFrame = state * 7; }
		public void TryLanding(Player p) { H.T("trylanding"); }
		public int GetIntendedGroundedFrame(Player p) { H.T("grounded"); return grounded; }
	}
	public class HermesSound { public int SoundType, SoundStyle, IntendedCooldown; }
	public struct SittingData { public bool isSitting; }
	public partial class Player
	{
		public enum CompositeArmStretchAmount { Full, None, Quarter, ThreeQuarters }
		public struct CompositeArmData { public bool enabled; public float rotation; }
		public struct SetMatchRequest { public Player Player; public int Head, Body, Legs, ArmorSlotRequested; public bool Male; }
		public sbyte shield, shoe, handon, handoff, backpack, tail, back, front, waist, neck, faceHead, faceMask, faceFlower, face, balloonFront, balloon, beard;
		public int cShield, cShieldFallback, eocDash, wings, cShoe, cMount, stringColor, yoraiz0rEye, coat, head, body, legs, itemAnimation, direction, height, width, jump, dashDelay;
		public bool shieldRaised, yoraiz0rDarkness, leinforsHair, hasFloatingTube, hasUnicornHorn, hasAngelHalo, hasRainbowCursor, wereWolf, forceWerewolf, hideWolf, boneArmor, frostArmor, hasFootball, pulley, drawingFootball;
		public bool armorEffectDrawShadow, armorEffectDrawShadowSubtle, armorEffectDrawShadowLokis, armorEffectDrawOutlines, armorEffectDrawOutlinesForbidden, armorEffectDrawShadowBasilisk, armorEffectDrawShadowEOCShield, socialGhost;
		public bool controlJump, wet, isPerformingJump_DownDash, stoned, slimeDontHyperJump, male, oldStyleParkour, dripping;
		public byte pulleyDir; public int whoAmI, grapCount; public float itemRotation; public Vector2 itemLocation; public CompositeArmData compositeFrontArm; public int[] grappling = new int[20];
		public Vector2 MountedCenter => new Vector2(position.X + (float)(width / 2), position.Y + 21f);
		public float stealth;
		public Vector2 velocity, position;
		public bool[] hideVisibleAccessory = new bool[20], usable = new bool[20];
		public int[] ownedProjectileCounts = new int[1000];
		public Item[] armor = new Item[20], dyes = new Item[10];
		public Item held = new Item();
		public Mount mount = new Mount();
		public SittingData sitting;
		public CompositeArmData compositeBackArm;
		public HermesSound hermesStepSound = new HermesSound();
		public bool Male => male;
		public bool SlimeDontHyperJump => slimeDontHyperJump;
		public Item HeldItem => held;
		public Vector2 Center => new Vector2(position.X + (float)(width / 2), position.Y + (float)(height / 2));
		public bool IsItemSlotUnlockedAndUsable(int slot) => usable[slot];
		public Item GetEffectiveArmor(int slot) => armor[slot];
		public Item GetEffectiveDye(int slot) => dyes[slot];
		public void SetCompositeArmBack(bool enabled, CompositeArmStretchAmount stretch, float rotation) { H.T("armback " + enabled + " " + stretch + " " + rotation.ToString("R")); compositeBackArm.enabled = enabled; compositeBackArm.rotation = rotation; }
#include_methods
		// unit 58's managed glue (PlayerUnit58Player.cs), the reference of the glue entries
		public void RefHermes()
		{
#include_hermes
		}
		public void RefFootball(Player p)
		{
#include_football
		}
#include_mountblock
	}
	public static class Program
	{
		static ulong _s = 88172645463325252UL;
		static ulong R() { _s ^= _s << 13; _s ^= _s >> 7; _s ^= _s << 17; return _s; }
		static int N(int n) { return (int)(R() % (ulong)n); }
		static readonly int[][] Combos = { new[] { 111, 73, 62 }, new[] { 134, 95, 79 }, new[] { 107, 69, 58 }, new[] { 110, 72, 61 }, new[] { 193, 194, 134 }, new[] { 156, 66, 55 }, new[] { 104, 67, 56 }, new[] { 283, 51, 47 }, new[] { 200, 198, 142 }, new[] { 171, 177, 112 }, new[] { 169, 175, 110 }, new[] { 170, 176, 111 }, new[] { 1, 209, 159 }, new[] { 5, 5, 5 }, new[] { 74, 48, 44 }, new[] { 76, 49, 45 }, new[] { 7, 7, 7 }, new[] { 22, 14, 14 }, new[] { 4, 27, 26 }, new[] { 189, 190, 130 }, new[] { 30, 17, 16 }, new[] { 36, 19, 18 }, new[] { 255, 229, 212 }, new[] { 157, 104, 98 }, new[] { 56, 36, 1 }, new[] { 267, 236, 219 }, new[] { 201, 166, 81 }, new[] { 46, 27, 26 }, new[] { 75, 7, 7 }, new[] { 0, 96, 140 } };
		static object Rand(Type t)
		{
			if (t == typeof(int)) return N(3) == 0 ? -1 : N(4) == 0 ? N(300) : N(40);
			if (t == typeof(sbyte)) return (sbyte)(N(3) == 0 ? -1 : N(40));
			if (t == typeof(bool)) return N(3) == 0;
			if (t == typeof(byte)) return (byte)(N(3) == 0 ? 30 : N(40));
			if (t == typeof(float)) return N(4) == 0 ? 0f : N(4) == 0 ? 1f : (N(2000) - 1000) / 97f;
			return null;
		}
		static void Fill(object o)
		{
			foreach (var f in o.GetType().GetFields(BindingFlags.Instance | BindingFlags.Public)) { object v = Rand(f.FieldType); if (v != null) f.SetValue(o, v); }
		}
		static Player Make(ulong seed)
		{
			ulong keep = _s; _s = seed | 1;
			var p = new Player();
			Fill(p);
			if (N(2) == 0) { int[] c = Combos[N(Combos.Length)]; p.head = c[0]; p.body = c[1]; p.legs = c[2]; }
			p.velocity = new Vector2((N(40) - 20) / 3f, N(3) == 0 ? 0f : (N(40) - 20) / 7f); p.position = new Vector2(N(5000) / 7f, N(3000) / 3f); p.width = 20; p.height = 42 + N(3);
			p.direction = N(2) == 0 ? 1 : -1;
			for (int i = 0; i < 20; i++) { p.hideVisibleAccessory[i] = N(3) == 0; p.usable[i] = N(4) != 0; var it = new Item(); Fill(it); if (N(3) == 0) it.type = new[] { 5540, 5541, 3580, 3581, 3929, 4404, 4563, 1987, 5075, 5587 }[N(10)]; p.armor[i] = it; }
			for (int i = 0; i < 10; i++) { var d = new Item(); d.dye = (byte)(N(2) == 0 ? 30 : N(40)); p.dyes[i] = d; }
			p.held = new Item { type = new[] { 4760, 4743, 1, 2, 357 }[N(5)] };
			p.ownedProjectileCounts[866] = N(2);
			var m = new Mount(); Fill(m); m.Type = N(3) == 0 ? new[] { 3, 10, 44, 45, 14, 48, 54, 57, 58, 59, 60, 0 }[N(12)] : N(80); m.DashSpeed = N(20) / 3f; m.RunSpeed = N(20) / 3f; p.mount = m;
			p.sitting.isSitting = N(3) == 0; p.compositeBackArm.enabled = N(3) == 0;
			p.hermesStepSound = new HermesSound { SoundType = N(5), SoundStyle = N(5), IntendedCooldown = N(5) };
			for (int i = 0; i < 6000; i++) ItemID.Sets.IsFood[i] = i % 7 == 0 || i == 1;
			for (int i = 0; i < 60; i++) { ArmorIDs.Back.Sets.DrawInTailLayer[i] = i % 5 == 1; ArmorIDs.Back.Sets.DrawInBackpackLayer[i] = i % 7 == 2; ArmorIDs.Shoe.Sets.MaleToFemaleID[i] = i % 4 == 0 ? i + 1 : 0; ArmorIDs.Face.Sets.DrawInFaceHeadLayer[i] = i % 6 == 0; ArmorIDs.Face.Sets.DrawInFaceMaskLayer[i] = i % 6 == 1; ArmorIDs.Face.Sets.DrawInFaceFlowerLayer[i] = i % 6 == 2; ArmorIDs.Balloon.Sets.DrawInFrontOfBackArmLayer[i] = i % 3 == 0; }
			for (int i = 0; i < 300; i++) ArmorIDs.Legs.Sets.IncompatibleWithFrogLeg[i] = i % 9 == 0;
			Main.rand = new UnifiedRandom(seed);
			_s = keep;
			return p;
		}
		static void Dump(StringBuilder sb, object o, string pre, int depth)
		{
			foreach (var f in o.GetType().GetFields(BindingFlags.Instance | BindingFlags.Public))
			{
				object v = f.GetValue(o);
				if (v == null) continue;
				if (v is float fl) sb.Append(pre + f.Name + "=" + BitConverter.ToInt32(BitConverter.GetBytes(fl), 0) + ";");
				else if (v is Array a) { sb.Append(pre + f.Name + "["); foreach (object e in a) { if (e is Item it) Dump(sb, it, "", depth + 1); else sb.Append(e).Append(','); } sb.Append("];"); }
				else if (f.FieldType.IsPrimitive || v is Vector2) sb.Append(pre + f.Name + "=" + v + ";");
				else if (depth < 2) Dump(sb, v, pre + f.Name + ".", depth + 1);
			}
		}
		static string Run(int entry, ulong seed, bool native)
		{
			H.Native = native; Player p = Make(seed); Player d = entry == 1 && (seed & 1) != 0 ? Make(seed ^ 0x9e3779b97f4a7c15UL) : p;
			if (entry == 6 && (seed & 1) != 0)
			{
				// Toward the flight-dust path: airborne, no grace, flying, no jump, the jump key held, no hover, mount type 0, both directions.
				if (p.velocity.Y == 0f) p.velocity.Y = 1.5f;
				p.mount.RunningGraceTime = 0; p.mount.FlyTime = 5; p.jump = 0; p.controlJump = true; p.mount.canHover = (seed & 8) != 0; p.mount.Type = (seed & 16) != 0 ? 0 : p.mount.Type;
			}
			H.Trace.Clear();
			string ret = "";
			try
			{
				switch (entry)
				{
				case 0: Call(p, "UpdateVisibleAccessories"); break;
				case 1: p.SetArmorEffectVisuals(d); break;
				case 2: p.ApplyArmorSoundAndDustChanges(); break;
				case 3: ret = p.ShouldDrawFootball().ToString(); break;
				case 4: if (native) Terraria.PortDiag.PlayerVisualsBridge.HermesAndArmorSound(p); else p.RefHermes(); break;
				case 5: if (native) Terraria.PortDiag.PlayerVisualsBridge.Football(p); else p.RefFootball(p); break;
				case 6: if (native) Terraria.PortDiag.PlayerVisualsBridge.MountBlock(p); else Player.PlayerFrameMountBlock(p); break;
				case 7:
				{
					bool special = (seed & 2) != 0;
					var rq = new Player.SetMatchRequest { Player = p, Head = p.head, Body = p.body, Legs = (seed & 4) != 0 ? -1 : p.legs, ArmorSlotRequested = (int)(seed % 4), Male = p.male };
					ret = Player.SetMatch(rq, ref special) + " " + special;
					break;
				}
				}
			}
			catch (Exception e) { while (e.InnerException != null) e = e.InnerException; ret = "threw " + e.GetType().Name; }
			var sb = new StringBuilder(ret + " | " + string.Join(",", H.Trace.ToArray()) + " || ");
			Dump(sb, p, "", 0);
			return sb.ToString();
		}
		static void Call(Player p, string name) { typeof(Player).GetMethod(name, BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public).Invoke(p, null); }
		public static int Go()
		{
			if (!Terraria.PortDiag.PlayerVisualsBridge.Live) { Console.WriteLine("native path not live"); return 2; }
			long cases = 0, bad = 0;
			string[] names = { "UpdateVisibleAccessories", "SetArmorEffectVisuals", "ApplyArmorSoundAndDustChanges", "ShouldDrawFootball", "hermes glue", "football glue", "mount block", "SetMatch" };
			for (int round = 0; round < 6000; round++)
				for (int e = 0; e < 8; e++)
				{
					ulong seed = R();
					string a = Run(e, seed, false), b = Run(e, seed, true);
					cases++;
					if (a != b && bad++ < 6)
					{
						int at = 0; while (at < a.Length && at < b.Length && a[at] == b[at]) at++;
						int from = Math.Max(0, at - 200);
						Console.WriteLine("MISMATCH " + names[e] + " round " + round + " at " + at + "\n  managed ..." + a.Substring(from, Math.Min(400, a.Length - from)) + "\n  native  ..." + b.Substring(from, Math.Min(400, b.Length - from)));
					}
				}
			Console.WriteLine("native calls " + Terraria.PortDiag.PlayerVisualsBridge.Calls);
			Console.WriteLine("DONE cases " + cases + " mismatches " + bad);
			return bad == 0 ? 0 : 1;
		}
	}
	public static class EntryPoint { public static int Main() { return Program.Go(); } }
}
