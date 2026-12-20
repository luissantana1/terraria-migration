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
//   Gore (24 bytes): position x, y, velocity x, y f32; type i32; scale f32.
//   Text: rectangle x, y, width, height i32; colour r, g, b, a u8; dramatic u8; dot u8; text (u16 units, then the UTF-16 units).
// Bounds: DustMax 256, GoreMax 32, TextMax 32 per tick (the rest are dropped), text at most 64 units.
internal static class HitFeed
{
	internal const byte Kind = 0x93;
	internal const int DustMax = 256, GoreMax = 32, TextMax = 32, TextUnits = 64;

	private static int _depth;
	private static bool _inDust;
	private static readonly List<byte[]> DustRecords = new List<byte[]>(), GoreRecords = new List<byte[]>(), TextRecords = new List<byte[]>();

	/// True inside a hit window of the linked scope.
	internal static bool Capturing => _depth > 0 && LinkedLocal.Active;
	/// True inside the capture re-entry of NewDust.
	internal static bool InDust => _inDust;

	private sealed class DustScope : IDisposable
	{
		private readonly IDisposable _rand;
		internal DustScope() { _inDust = true; _rand = Main.SwapRandom("Effects"); }
		public void Dispose() { _rand.Dispose(); _inDust = false; }
	}

	internal static IDisposable EnterDust() => new DustScope();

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
		for (int i = 0; i < 6000; i++)
		{
			Dust d = Main.dust[i];
			if (d == null || !d.active) continue;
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
		if (!Capturing || GoreRecords.Count >= GoreMax) return;
		var w = new Writer();
		w.Float(position.X); w.Float(position.Y); w.Float(velocity.X); w.Float(velocity.Y); w.Int(type); w.Float(scale);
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
