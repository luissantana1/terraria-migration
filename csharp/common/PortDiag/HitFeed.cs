using System;
using System.Collections.Generic;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// Plan 72, 10a visual follow-up item 13 (hits, no bump): the effects of a hit. The linked host runs vanilla's StrikeNPC and
// NPC.HitEffect, but under netMode 2 `Dust.NewDust`, `Gore.NewGore` and `CombatText.NewText` return at once, so nothing reached the
// client (no hit dust, no gore, no damage number). The rewriter's `hit-feed` mode hooks the three (Dust.cs, Gore.cs, CombatText.cs):
//  - Dust: while `Capturing` (inside a HitEffect call, linked scope only) NewDust runs for real once (the dedicated-server return and the
//    screen test are open, the draws come from the "Effects" random stream, so the simulation's streams are not touched). At the end of
//    the hit, every active dust of `Main.dust` is the hit's (the host runs no other dust): its final state, after HitEffect's own
//    changes (noGravity, velocity scale, ...), goes into the frame and the slot is freed. The client puts the same dust in its pool.
//  - Gore: the arguments of the `NewGore` calls of the hit (the client's NewGore port places it).
//  - Combat text: the arguments of every `CombatText.NewText` of the linked tick (strike numbers, heals; the client measures with its
//    fonts and runs vanilla's NewText, Update and draw).
// Down-frame kind 0x93 every tick, before the snapshot (u32 length, then the payload):
//   kind u8 0x93; zero u8; dust count u16; gore count u16; text count u16; then the dust records, the gore records, the text records.
//   Dust (57 bytes): position x, y, velocity x, y, fadeIn, scale, rotation f32; flags u8 (1 noGravity, 2 noLight, 4 noLightEmittance,
//     8 fullBright, 16 firstFrame); type i32; colour r, g, b, a u8; alpha i32; frame x, y, width, height i32.
//   Gore (53 bytes): position x, y, velocity x, y f32; type i32; scale f32 (the NewGore arguments); then what the caller changed on the
//     gore after NewGore: flags u8 (1 velocity, 2 position, 4 alpha, 8 timeLeft, 16 scale, 32 sticky changed, 64 the sticky value), the
//     final velocity x, y f32, the position change x, y f32, alpha i32, timeLeft i32, scale f32.
//   Text: rectangle x, y, width, height i32; colour r, g, b, a u8; dramatic u8; dot u8; text (u16 units, then the UTF-16 units).
// Bounds: DustMax 1024, GoreMax 128, TextMax 32 per tick (the rest are dropped; dust near the player's screen goes first), text at most 64 units.
// Since 2026-12-23 one window spans the whole linked tick (`BeginTick` after LinkedLocal.Begin, `EndTick` after SimEffects.Play), so the dust
// and gore of projectiles, NPCs, tiles and the deferred effects reach the client too; the windows of single methods nest inside it and do
// nothing more. `NPC.FindFrame` is muted (`OpenFrame`): the client's own FindFrame port makes that dust and gore.
internal static class HitFeed
{
	internal const byte Kind = 0x93;
	internal const int DustMax = 1024, GoreMax = 128, TextMax = 32, TextUnits = 64;

	private static int _depth;
	private static bool _inDust;
	private static readonly List<byte[]> DustRecords = new List<byte[]>(), GoreRecords = new List<byte[]>(), TextRecords = new List<byte[]>();

	/// True inside a hit window of the linked scope.
	internal static bool Capturing => _depth > 0 && !_muted && LinkedLocal.Active;
	/// True inside the capture re-entry of NewDust.
	internal static bool InDust => _inDust;

	private sealed class DustScope : IDisposable
	{
		private readonly IDisposable _rand;
		internal DustScope() { _inDust = true; _rand = Main.SwapRandom("Effects"); }
		public void Dispose() { _rand.Dispose(); _inDust = false; }
	}

	internal static IDisposable EnterDust() => new DustScope();

	private static bool _muted;

	/// The window of the linked tick (SimHost.BeginTick and EndTickBody).
	internal static void BeginTick() { _depth = 0; _muted = false; _goreOpen = false; Begin(); }
	internal static void EndTick()
	{
		if (_depth == 0) return;
		_depth = 1; End();
		if (Tag == null) return;
		// Capture-only (CensusEvents `projkill`): what one projectile's death sent, as counts, the dust's box and the gore's positions.
		float x0 = 1e9f, y0 = 1e9f, x1 = -1e9f, y1 = -1e9f; var kinds = new SortedDictionary<int, int>(); var sb = new System.Text.StringBuilder();
		foreach (byte[] r in DustRecords) { float x = BitConverter.ToSingle(r, 0), y = BitConverter.ToSingle(r, 4); x0 = Math.Min(x0, x); y0 = Math.Min(y0, y); x1 = Math.Max(x1, x); y1 = Math.Max(y1, y); int k = BitConverter.ToInt32(r, 29); kinds.TryGetValue(k, out int n); kinds[k] = n + 1; }
		foreach (var kv in kinds) sb.Append(" " + kv.Key + ":" + kv.Value);
		sb.Append(" box " + x0.ToString("F1") + " " + y0.ToString("F1") + " " + x1.ToString("F1") + " " + y1.ToString("F1") + " gore");
		foreach (byte[] r in GoreRecords) sb.Append(" " + BitConverter.ToInt32(r, 16) + "@" + BitConverter.ToSingle(r, 0).ToString("F1") + "," + BitConverter.ToSingle(r, 4).ToString("F1") + "/" + r[24] + "/" + BitConverter.ToSingle(r, 25).ToString("F2") + "," + BitConverter.ToSingle(r, 29).ToString("F2"));
		Console.WriteLine("[CAP] projkill " + Tag + " dust " + DustRecords.Count + sb);
		Tag = null;
	}

	internal static string Tag;

	/// The `NPC.FindFrame` entry hook (rewriter `hit-feed`): no dust or gore is recorded inside it.
	public static bool OpenFrame()
	{
		if (_muted || !LinkedLocal.Active) return false;
		_muted = true;
		return true;
	}

	public static void CloseFrame() { _muted = false; }

	private static float _dCount;
	private static int _lavaBubbles;

	/// Opens a hit window (HitEffect, the strike's gore): the dust it makes is captured until `End`.
	internal static void Begin()
	{
		if (!LinkedLocal.Active) return;
		if (_depth == 0) { _dCount = Dust.dCount; _lavaBubbles = Dust.lavaBubbles; }
		_depth++;
	}

	/// Closes the window; the outermost close harvests the dust.
	internal static void End()
	{
		if (_depth == 0) return;
		_depth--;
		if (_depth > 0) return;
		CloseGore();
		// Vanilla's NewDust makes no dust further than 400 px outside the screen (at most 1920 x 1200 world pixels). The host does not know the
		// client's screen, so all of it goes, the dust around the player first in case the bound is reached.
		Vector2 eye = Main.player[SyntheticPlayer.Slot].Center;
		for (int pass = 0; pass < 2; pass++)
			for (int i = 0; i < 6000; i++)
			{
				Dust d = Main.dust[i];
				if (d == null || !d.active) continue;
				if (pass == 0 && (Math.Abs(d.position.X - eye.X) > 1360f || Math.Abs(d.position.Y - eye.Y) > 1000f)) continue;
				if (DustRecords.Count < DustMax) DustRecords.Add(DustRecord(d));
				d.active = false;
			}
		Dust.dCount = _dCount; Dust.lavaBubbles = _lavaBubbles;
	}

	/// The `NPC.HitEffect` entry hook (rewriter `hit-feed`): opens the window of the outermost HitEffect of the linked scope.
	public static bool OpenHit()
	{
		if (_depth > 0 || !LinkedLocal.Active) return false;
		Begin();
		return true;
	}

	public static void CloseHit() { End(); }

	/// The `Player.UpdateCSharp` entry hook (rewriter `hit-feed`): opens a window around the linked player's managed update, so the
	/// dust it makes (the liquid splashes and the rest) reaches the client.
	public static bool OpenPlayer(int i)
	{
		if (_depth > 0 || !LinkedLocal.Active || i != SyntheticPlayer.Slot) return false;
		Begin();
		return true;
	}

	internal static void Run(Action a)
	{
		Begin();
		try { a(); } finally { End(); }
	}

	// The hooks (rewriter `hit-feed`): record only in the linked scope.
	public static void NewGore(Vector2 position, Vector2 velocity, int type, float scale)
	{
		if (!Capturing || GoreRecords.Count + (_goreOpen ? 1 : 0) >= GoreMax) return;
		CloseGore();
		if (type == -1) return;
		// The host has no gore (NewGore returns the spare slot 600), but the callers go on to change that slot: it is set to what vanilla's
		// NewGore leaves, the changes are read back at the next gore or at the end of the window, and they travel with the arguments.
		Gore g = Main.gore[600];
		g.position = position; g.velocity = velocity; g.scale = scale; g.alpha = 0; g.sticky = true; g.timeLeft = Gore.goreTime;
		if (type < 570 || type > 572)
			using (Main.SwapRandom("Effects"))
			{
				g.velocity.Y -= (float)Main.rand.Next(10, 31) * 0.1f;
				g.velocity.X += (float)Main.rand.Next(-20, 21) * 0.1f;
			}
		if (type == 16 || type == 17) { g.alpha = 100; g.scale = 0.7f; }
		if (type >= 375 && type <= 377) g.alpha = 100;
		_goreOpen = true; _goreType = type; _goreArgScale = scale; _goreVelocity0 = velocity;
		_gorePosition = position; _goreVelocity = g.velocity; _goreScale = g.scale; _goreAlpha = g.alpha;
	}

	private static bool _goreOpen;
	private static int _goreType, _goreAlpha;
	private static float _goreArgScale, _goreScale;
	private static Vector2 _gorePosition, _goreVelocity, _goreVelocity0;

	/// Records the open gore with what its caller changed on it.
	private static void CloseGore()
	{
		if (!_goreOpen) return;
		_goreOpen = false;
		Gore g = Main.gore[600];
		byte flags = 0;
		if (g.velocity != _goreVelocity) flags |= 1;
		if (g.position != _gorePosition) flags |= 2;
		if (g.alpha != _goreAlpha) flags |= 4;
		if (g.timeLeft != Gore.goreTime) flags |= 8;
		if (g.scale != _goreScale) flags |= 16;
		if (!g.sticky) flags |= 32;
		var w = new Writer();
		w.Float(_gorePosition.X); w.Float(_gorePosition.Y); w.Float(_goreVelocity0.X); w.Float(_goreVelocity0.Y); w.Int(_goreType); w.Float(_goreArgScale);
		w.Byte(flags); w.Float(g.velocity.X); w.Float(g.velocity.Y); w.Float(g.position.X - _gorePosition.X); w.Float(g.position.Y - _gorePosition.Y);
		w.Int(g.alpha); w.Int(g.timeLeft); w.Float(g.scale);
		GoreRecords.Add(w.Bytes());
	}

	public static void NewText(Rectangle location, Color color, string text, bool dramatic, bool dot)
	{
		if (!LinkedLocal.Active || TextRecords.Count >= TextMax) return;
		var w = new Writer();
		w.Int(location.X); w.Int(location.Y); w.Int(location.Width); w.Int(location.Height);
		w.Byte(color.R); w.Byte(color.G); w.Byte(color.B); w.Byte(color.A);
		w.Byte(dramatic ? (byte)1 : (byte)0); w.Byte(dot ? (byte)1 : (byte)0);
		string t = text ?? "";
		if (t.Length > TextUnits) t = t.Substring(0, TextUnits);
		w.Short((ushort)t.Length);
		foreach (char c in t) w.Short(c);
		TextRecords.Add(w.Bytes());
	}

	private static byte[] DustRecord(Dust d)
	{
		var w = new Writer();
		w.Float(d.position.X); w.Float(d.position.Y); w.Float(d.velocity.X); w.Float(d.velocity.Y);
		w.Float(d.fadeIn); w.Float(d.scale); w.Float(d.rotation);
		byte flags = 0;
		if (d.noGravity) flags |= 1;
		if (d.noLight) flags |= 2;
		if (d.noLightEmittance) flags |= 4;
		if (d.fullBright) flags |= 8;
		if (d.firstFrame) flags |= 16;
		w.Byte(flags);
		w.Int(d.type);
		w.Byte(d.color.R); w.Byte(d.color.G); w.Byte(d.color.B); w.Byte(d.color.A);
		w.Int(d.alpha);
		w.Int(d.frame.X); w.Int(d.frame.Y); w.Int(d.frame.Width); w.Int(d.frame.Height);
		return w.Bytes();
	}

	// The down-frame of this tick (drains the queues). Always sent (counts of 0 when nothing was recorded).
	internal static byte[] Build()
	{
		int payload = 2 + 2 + 2 + 2;
		foreach (var r in DustRecords) payload += r.Length;
		foreach (var r in GoreRecords) payload += r.Length;
		foreach (var r in TextRecords) payload += r.Length;
		byte[] b = new byte[4 + payload];
		uint len = (uint)payload;
		b[0] = (byte)len; b[1] = (byte)(len >> 8); b[2] = (byte)(len >> 16); b[3] = (byte)(len >> 24);
		b[4] = Kind; b[5] = 0;
		b[6] = (byte)DustRecords.Count; b[7] = (byte)(DustRecords.Count >> 8);
		b[8] = (byte)GoreRecords.Count; b[9] = (byte)(GoreRecords.Count >> 8);
		b[10] = (byte)TextRecords.Count; b[11] = (byte)(TextRecords.Count >> 8);
		int at = 12;
		foreach (var list in new[] { DustRecords, GoreRecords, TextRecords })
		{
			foreach (var r in list) { Buffer.BlockCopy(r, 0, b, at, r.Length); at += r.Length; }
			list.Clear();
		}
		return b;
	}

	private sealed class Writer
	{
		private readonly List<byte> _b = new List<byte>();
		public void Byte(byte v) { _b.Add(v); }
		public void Short(ushort v) { _b.Add((byte)v); _b.Add((byte)(v >> 8)); }
		public void Int(int v) { for (int k = 0; k < 4; k++) _b.Add((byte)(v >> (8 * k))); }
		public void Float(float v) { Int(BitConverter.ToInt32(BitConverter.GetBytes(v), 0)); }
		public byte[] Bytes() => _b.ToArray();
	}
}
