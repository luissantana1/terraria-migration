using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Runtime.CompilerServices;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;

namespace Terraria.PortDiag;

/// Plan 69 (7a, question 3): the draw-recording shim. `tools/rewriter --mode draw-record` routes every SpriteBatch.Draw
/// call in Main's NPC, projectile and dust draw methods through these overloads. Each one forwards to the same
/// SpriteBatch.Draw overload with the same arguments. With DRAW_RECORD unset nothing is logged, so the game draws the
/// same. With DRAW_RECORD=<path> each call is also appended to <path> as one JSON line (format: plans/69, 7a spike result).
public static class DrawRecorder
{
	private static readonly string Path = Environment.GetEnvironmentVariable("DRAW_RECORD");
	private static readonly bool On = !string.IsNullOrEmpty(Path);
	private static StreamWriter _writer;
	private static long _seq;
	private static readonly Dictionary<Texture2D, string> Names = new Dictionary<Texture2D, string>();

	/// Gives a texture the asset path it was loaded from (the probe calls this; the record shows it as "tex").
	public static void Name(Texture2D texture, string asset)
	{
		if (texture != null && asset != null) Names[texture] = asset;
	}

	private static string F(float f) => f.ToString("R", CultureInfo.InvariantCulture);
	private static string V(Vector2 v) => "[" + F(v.X) + "," + F(v.Y) + "]";
	private static string R(Rectangle r) => "[" + r.X + "," + r.Y + "," + r.Width + "," + r.Height + "]";
	private static string RN(Rectangle? r) => r.HasValue ? R(r.Value) : "null";
	private static string C(Color c) => "[" + c.R + "," + c.G + "," + c.B + "," + c.A + "]";

	/// Writes a case marker line, {"mark":"<label>"}, before one entity's draws (the probe calls it per case). Nothing is written
	/// with DRAW_RECORD unset, and marks do not take a seq number.
	public static void Mark(string label)
	{
		if (!On) return;
		try
		{
			if (_writer == null) _writer = new StreamWriter(Path, false) { AutoFlush = true };
			_writer.WriteLine("{\"mark\":\"" + label + "\"}");
		}
		catch (Exception e)
		{
			Console.Error.WriteLine("[DRAW_RECORD] write failed: " + e.Message);
		}
	}

	private static void Line(string caller, string shape, Texture2D texture, string dst, Rectangle? src, Color color,
		float rotation, Vector2 origin, Vector2 scale, SpriteEffects effects, float depth)
	{
		try
		{
			if (_writer == null) _writer = new StreamWriter(Path, false) { AutoFlush = true };
			string name;
			if (!Names.TryGetValue(texture, out name)) name = texture.Name ?? "";
			_writer.WriteLine("{\"seq\":" + (++_seq) + ",\"caller\":\"" + caller + "\",\"shape\":\"" + shape
				+ "\",\"tex\":\"" + name + "\",\"tex_size\":[" + texture.Width + "," + texture.Height + "]"
				+ ",\"src\":" + RN(src) + ",\"dst\":" + dst + ",\"rot\":" + F(rotation) + ",\"origin\":" + V(origin)
				+ ",\"scale\":" + V(scale) + ",\"color\":" + C(color) + ",\"fx\":" + (int)effects
				+ ",\"depth\":" + F(depth) + "}");
		}
		catch (Exception e)
		{
			Console.Error.WriteLine("[DRAW_RECORD] write failed: " + e.Message);
		}
	}

	public static void Draw(SpriteBatch sb, Texture2D texture, Vector2 position, Rectangle? sourceRectangle, Color color,
		float rotation, Vector2 origin, Vector2 scale, SpriteEffects effects, float layerDepth, [CallerMemberName] string caller = null)
	{
		if (On) Line(caller, "pos+src+rot+origin+vscale", texture, V(position), sourceRectangle, color, rotation, origin, scale, effects, layerDepth);
		sb.Draw(texture, position, sourceRectangle, color, rotation, origin, scale, effects, layerDepth);
	}

	public static void Draw(SpriteBatch sb, Texture2D texture, Vector2 position, Rectangle? sourceRectangle, Color color,
		float rotation, Vector2 origin, float scale, SpriteEffects effects, float layerDepth, [CallerMemberName] string caller = null)
	{
		if (On) Line(caller, "pos+src+rot+origin+fscale", texture, V(position), sourceRectangle, color, rotation, origin, new Vector2(scale, scale), effects, layerDepth);
		sb.Draw(texture, position, sourceRectangle, color, rotation, origin, scale, effects, layerDepth);
	}

	public static void Draw(SpriteBatch sb, Texture2D texture, Rectangle destinationRectangle, Rectangle? sourceRectangle, Color color,
		float rotation, Vector2 origin, SpriteEffects effects, float layerDepth, [CallerMemberName] string caller = null)
	{
		if (On) Line(caller, "dstrect+src+rot+origin", texture, R(destinationRectangle), sourceRectangle, color, rotation, origin, Vector2.One, effects, layerDepth);
		sb.Draw(texture, destinationRectangle, sourceRectangle, color, rotation, origin, effects, layerDepth);
	}
}
