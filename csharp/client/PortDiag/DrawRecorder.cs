using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Runtime.CompilerServices;
using System.Text;
using Microsoft.Xna.Framework;
using Microsoft.Xna.Framework.Graphics;
using ReLogic.Graphics;
using Terraria.Graphics;

namespace Terraria.PortDiag;

/// Plan 69 (7a, question 3): the draw-recording shim. `tools/rewriter --mode draw-record` routes every SpriteBatch.Draw
/// call in Main's NPC, projectile, dust and background draw methods through these overloads. Each one forwards to the same
/// SpriteBatch.Draw overload with the same arguments. With DRAW_RECORD unset nothing is logged, so the game draws the
/// same. With DRAW_RECORD=<path> each call is also appended to <path> as one JSON line (format: plans/69, 7a spike result).
///
/// Plan 69 (7f3): the background draws also feed a digest (`TakeDigest`): every call is folded into a 64-bit FNV-1a hash
/// over its canonical text (the same fields in the same order as `trs_present::bg_draw::canonical`, with every float as its
/// bits), whether or not the JSON line is written. `Suspend` stops the JSON lines and keeps the digest, so a sweep can record
/// the full draw list of some ticks and the digest of all of them.
public static class DrawRecorder
{
	private static readonly string Path = Environment.GetEnvironmentVariable("DRAW_RECORD");
	private static readonly bool On = !string.IsNullOrEmpty(Path);
	private static StreamWriter _writer;
	private static long _seq;
	private static readonly Dictionary<Texture2D, string> Names = new Dictionary<Texture2D, string>();

	/// Plan 69 (7f3): when true, the JSON lines are not written (the digest still is).
	public static bool Suspend;

	private static ulong _digest = 14695981039346656037UL;
	private static long _digestCount;
	private static long _jsonCount;

	// Plan 69 (7f4a): the surface draws (callers `DrawSurfaceBG*`) have their own digest, so the background digest above keeps
	// its 7f3 meaning (its values do not change when the surface scope is added).
	private static ulong _surfDigest = 14695981039346656037UL;
	private static long _surfDigestCount;

	/// Plan 69 (7f3): the JSON lines written since the last `TakeDigest` (0 while `Suspend`).
	public static long JsonLines => _jsonCount;

	/// Gives a texture the asset path it was loaded from (the probe calls this; the record shows it as "tex").
	public static void Name(Texture2D texture, string asset)
	{
		if (texture != null && asset != null) Names[texture] = asset;
	}

	/// Plan 69 (7f3): the digest of the draws since the last call (their count and the FNV-1a hash), then reset.
	public static void TakeDigest(out long count, out ulong hash)
	{
		count = _digestCount;
		hash = _digest;
		_digestCount = 0;
		_jsonCount = 0;
		_digest = 14695981039346656037UL;
	}

	// Plan 69 (7f5): the cloud draws (the arguments of `IHorizonRenderer.DrawCloud`, fed by the probe's horizon renderer) have
	// their own digest: they are not sprite draws of the recorder, and the background digests above keep their meaning.
	private static ulong _cloudDigest = 14695981039346656037UL;
	private static long _cloudDigestCount;

	/// Plan 69 (7f5): one cloud draw's canonical text into the cloud digest (the same FNV-1a 64 over the text and a newline).
	public static void FeedCloud(string canon)
	{
		_cloudDigestCount++;
		foreach (char ch in canon + "\n")
		{
			_cloudDigest ^= (byte)ch;
			_cloudDigest *= 1099511628211UL;
		}
	}

	/// Plan 69 (7f5): the cloud digest since the last call (count and hash), then reset.
	public static void TakeCloudDigest(out long count, out ulong hash)
	{
		count = _cloudDigestCount;
		hash = _cloudDigest;
		_cloudDigestCount = 0;
		_cloudDigest = 14695981039346656037UL;
	}

	/// Plan 69 (7f4a): the digest of the surface draws (`DrawSurfaceBG*` callers) since the last call, then reset.
	public static void TakeSurfaceDigest(out long count, out ulong hash)
	{
		count = _surfDigestCount;
		hash = _surfDigest;
		_surfDigestCount = 0;
		_surfDigest = 14695981039346656037UL;
	}

	private static string F(float f) => f.ToString("R", CultureInfo.InvariantCulture);
	private static string V(Vector2 v) => "[" + F(v.X) + "," + F(v.Y) + "]";
	private static string R(Rectangle r) => "[" + r.X + "," + r.Y + "," + r.Width + "," + r.Height + "]";
	private static string RN(Rectangle? r) => r.HasValue ? R(r.Value) : "null";
	private static string C(Color c) => "[" + c.R + "," + c.G + "," + c.B + "," + c.A + "]";
	private static string Bits(float f) => BitConverter.SingleToInt32Bits(f).ToString("x8", CultureInfo.InvariantCulture);
	/// plan 69, 7g4 s3: the float bits as a JSON string (the strip rows are read by json.loads).
	private static string QBits(float f) => "\"" + Bits(f) + "\"";
	private static string BitsV(Vector2 v) => Bits(v.X) + "," + Bits(v.Y);

	/// Plan 69 (7e1): the sprite buffer's quads (`SpriteDrawBuffer.DrawRange`, rewritten by tools/rewriter, draw-record mode). Each
	/// quad drawn writes one line, {"buf":{"tex","w","h","v":[4 vertices]}}, a vertex being [x, y, z, colour RGBA, u, v] (floats as
	/// IEEE bits). Nothing is written with DRAW_RECORD unset. `BufferCpuOnly` (PLAYER_SWEEP_ALL): the probe skips the buffer's
	/// GPU calls after this record, because its vertex buffer faults natively in the headless probe (plan 69, "7e1 status").
	public static readonly bool BufferCpuOnly = Environment.GetEnvironmentVariable("PLAYER_SWEEP_ALL") != null;

	/// Plan 69 (7e3): the layer that queued each non-null entry of the player's draw cache, in cache order. The sprite buffer's
	/// index k is the k-th such entry when `DrawPlayer_RenderAllLayers` queues them, so a quad's record names its layer. Filled by
	/// `LayerEnd` (the probe's rewrite of `LegacyPlayerRenderer.DrawPlayer_UseNormalLayers`), cleared by `Mark`.
	private static readonly List<string> CacheLayers = new List<string>();
	// Plan 69 (7e4-e2): the shader id of each cache entry (DrawData.shader), parallel to CacheLayers; written as "sh".
	private static readonly List<int> CacheShaders = new List<int>();

	/// Plan 69 (7e3): before one layer call of `DrawPlayer_UseNormalLayers`: the draw cache's length (the call's first entry).
	public static int LayerStart(List<Terraria.DataStructures.DrawData> cache) => cache.Count;

	/// Plan 69 (7e3): after one layer call: the entries it added with a texture are attributed to `layer`.
	public static void LayerEnd(string layer, List<Terraria.DataStructures.DrawData> cache, int start)
	{
		if (!On) return;
		// Plan 69 (7e7-m): DrawPlayer_31_ProjectileOverArm sets projectileDrawPosition to the cache count at its call (its start); the
		// record names it as {"proj31":{"start":N}} in the state (the checker compares the port's index with it).
		if (layer == "DrawPlayer_31_ProjectileOverArm")
		{
			if (_writer == null) _writer = new StreamWriter(Path, false) { AutoFlush = true };
			_writer.WriteLine("{\"proj31\":{\"start\":" + start + "}}");
		}
		for (int i = start; i < cache.Count; i++) if (cache[i].texture != null) { CacheLayers.Add(layer); CacheShaders.Add(cache[i].shader); }
	}

	public static void BufferRange(Texture[] textures, VertexPositionColorTexture[] vertices, int index, int count)
	{
		if (!On) return;
		try
		{
			if (_writer == null) _writer = new StreamWriter(Path, false) { AutoFlush = true };
			for (int i = index; i < index + count; i++)
			{
				Texture2D t2 = textures[i] as Texture2D;
				var sb = new StringBuilder();
				// layer: the draw cache's layer of this queued quad ("" when the quad was not queued by a layer); k: its index.
				sb.Append("{\"buf\":{\"layer\":\"").Append(i < CacheLayers.Count ? CacheLayers[i] : "").Append("\",\"k\":").Append(i)
					.Append(",\"tex\":\"").Append(t2 == null ? "" : NameOf(t2)).Append("\",\"w\":").Append(t2 == null ? 0 : t2.Width)
					.Append(",\"h\":").Append(t2 == null ? 0 : t2.Height).Append(",\"sh\":").Append(i < CacheShaders.Count ? CacheShaders[i] : 0).Append(",\"v\":[");
				for (int k = 0; k < 4; k++)
				{
					VertexPositionColorTexture vt = vertices[i * 4 + k];
					if (k > 0) sb.Append(',');
					sb.Append('[').Append(Bits(vt.Position.X)).Append(',').Append(Bits(vt.Position.Y)).Append(',').Append(Bits(vt.Position.Z)).Append(',')
						.Append(vt.Color.R).Append(',').Append(vt.Color.G).Append(',').Append(vt.Color.B).Append(',').Append(vt.Color.A).Append(',')
						.Append(Bits(vt.TextureCoordinate.X)).Append(',').Append(Bits(vt.TextureCoordinate.Y)).Append(']');
				}
				sb.Append("]}}");
				_writer.WriteLine(sb.ToString());
				_jsonCount++;
			}
		}
		catch (Exception e)
		{
			Console.Error.WriteLine("[DRAW_RECORD] write failed: " + e.Message);
		}
	}

	// plan 69, 7g4 s3: the misc shader the next strip is drawn with (MiscShaderData.Apply, rewriter draw-record mode).
	private static object _misc;

	/// plan 69, 7g4 s3: the MiscShaderData of the strips that follow (set by its Apply; only with DRAW_RECORD).
	public static void SetMisc(object misc)
	{
		if (On) _misc = misc;
	}

	// Reads a private field of the object or of its base classes (probe code only).
	private static object Fld(object o, string name)
	{
		for (Type t = o.GetType(); t != null; t = t.BaseType)
		{
			var f = t.GetField(name, System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.Instance);
			if (f != null) return f.GetValue(o);
		}
		return null;
	}

	/// plan 69, 7g4 s3: one vertex strip (VertexStrip.DrawTrail's `_vertices`, the first `count` entries, and `_indices`, the first
	/// `indexCount`), written as {"strip":{...}} with the misc shader's name and uniforms. Floats as IEEE bits, as the buffer rows.
	/// Each vertex: [pos x, pos y, colour r, g, b, a, uv x, y, z]; the record is the draw's vertex list in call order.
	public static void Strip(Array vertices, int count, short[] indices, int indexCount)
	{
		if (!On) return;
		try
		{
			if (_writer == null) _writer = new StreamWriter(Path, false) { AutoFlush = true };
			var sb = new StringBuilder();
			sb.Append("{\"strip\":{\"misc\":\"");
			if (_misc != null)
			{
				sb.Append((string)Fld(_misc, "_passName")).Append("\",\"u\":{");
				var c = (Vector3)Fld(_misc, "_uColor");
				var s = (Vector3)Fld(_misc, "_uSecondaryColor");
				var d = (Vector4)Fld(_misc, "_shaderSpecificData");
				sb.Append("\"col\":[").Append(QBits(c.X)).Append(',').Append(QBits(c.Y)).Append(',').Append(QBits(c.Z)).Append("],")
					.Append("\"sec\":[").Append(QBits(s.X)).Append(',').Append(QBits(s.Y)).Append(',').Append(QBits(s.Z)).Append("],")
					.Append("\"sat\":").Append(QBits((float)Fld(_misc, "_uSaturation"))).Append(',')
					.Append("\"op\":").Append(QBits((float)Fld(_misc, "_uOpacity"))).Append(',')
					.Append("\"ssd\":[").Append(QBits(d.X)).Append(',').Append(QBits(d.Y)).Append(',').Append(QBits(d.Z)).Append(',').Append(QBits(d.W)).Append("]}");
			}
			else sb.Append("\",\"u\":null");
			sb.Append(",\"n\":").Append(count).Append(",\"v\":[");
			for (int i = 0; i < count; i++)
			{
				object e = vertices.GetValue(i);
				var p = (Vector2)Fld(e, "Position");
				var col = (Color)Fld(e, "Color");
				var uv = (Vector3)Fld(e, "TexCoord");
				if (i > 0) sb.Append(',');
				sb.Append('[').Append(QBits(p.X)).Append(',').Append(QBits(p.Y)).Append(',')
					.Append(col.R).Append(',').Append(col.G).Append(',').Append(col.B).Append(',').Append(col.A).Append(',')
					.Append(QBits(uv.X)).Append(',').Append(QBits(uv.Y)).Append(',').Append(QBits(uv.Z)).Append(']');
			}
			sb.Append("],\"i\":[");
			for (int k = 0; k < indexCount; k++)
			{
				if (k > 0) sb.Append(',');
				sb.Append(indices[k]);
			}
			sb.Append("]}}");
			_writer.WriteLine(sb.ToString());
			_jsonCount++;
		}
		catch (Exception e)
		{
			Console.Error.WriteLine("[DRAW_RECORD] write failed: " + e.Message);
		}
	}

	/// Writes a case marker line, {"mark":"<label>"}, before one entity's draws (the probe calls it per case). Nothing is written
	/// with DRAW_RECORD unset, and marks do not take a seq number.
	public static void Mark(string label)
	{
		CacheLayers.Clear();
		CacheShaders.Clear();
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

	/// plan 69, 7g1 a1 (user decision Q5, 2026-12-10): the blend of the SpriteBatch batch now open. The rewriter's Begin hook
	/// calls SetBlend with the batch's blend state, its End hook with null. Starts as `unset` (no batch seen yet).
	public static string CurrentBlend = "unset";

	public static void SetBlend(BlendState state)
	{
		CurrentBlend = state == null ? "none" : BlendName(state);
	}

	/// plan 69, 7g3 g item 3: the entity shader (a dye id) of the draw now recorded. The rewriter's hook around each
	/// `if (CurrentDrawnEntityShader > 0)` of EntitySpriteDraw sets it to that id (0 otherwise) and resets it after the block, so
	/// the draws vanilla dyes through EntitySpriteDraw carry the id and direct SpriteBatch.Draw calls carry 0. Each row has "shader".
	public static int CurrentShader;

	public static void SetShader(int id)
	{
		CurrentShader = id;
	}

	private static System.Collections.IList _armorList;

	/// plan 69, 7g3 g item 5: DrawDust's batch switch (`armorShaderData = dust.shader`): the dust's ArmorShaderData as its registry
	/// index (the packed local id of GameShaders.Armor, 1-based), 0 for null, -1 for an object outside the registry (the team
	/// armour's per-team dust shaders). Only read when DRAW_RECORD is on.
	public static void SetShaderObject(Terraria.Graphics.Shaders.ArmorShaderData data)
	{
		if (!On) return;
		if (data == null) { CurrentShader = 0; return; }
		if (_armorList == null)
		{
			var f = typeof(Terraria.Graphics.Shaders.ArmorShaderDataSet).GetField("_shaderData", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance);
			_armorList = (System.Collections.IList)f.GetValue(Terraria.Graphics.Shaders.GameShaders.Armor);
		}
		int at = _armorList.IndexOf(data);
		CurrentShader = at < 0 ? -1 : at + 1;
	}

	private static string BlendName(BlendState s)
	{
		if (ReferenceEquals(s, BlendState.AlphaBlend)) return "alpha";
		if (ReferenceEquals(s, BlendState.Additive)) return "additive";
		// vanilla's Main._multiplyBlendState (Main.cs 27952-27963): ReverseSubtract, source alpha, destination one.
		if (s.ColorBlendFunction == BlendFunction.ReverseSubtract && s.ColorSourceBlend == Blend.SourceAlpha && s.ColorDestinationBlend == Blend.One) return "multiply";
		return "other:" + s.ColorSourceBlend + "/" + s.ColorDestinationBlend + "/" + s.ColorBlendFunction;
	}

	private static string NameOf(Texture2D texture)
	{
		string name;
		if (!Names.TryGetValue(texture, out name)) name = texture.Name ?? "";
		return name;
	}

	private static void Digest(string canon, string caller)
	{
		bool surface = caller != null && caller.StartsWith("DrawSurfaceBG", StringComparison.Ordinal);
		if (surface) _surfDigestCount++; else _digestCount++;
		foreach (char ch in canon + "\n")
		{
			if (surface)
			{
				_surfDigest ^= (byte)ch;
				_surfDigest *= 1099511628211UL;
			}
			else
			{
				_digest ^= (byte)ch;
				_digest *= 1099511628211UL;
			}
		}
	}

	/// The canonical text of one draw (plan 69, 7f3): the texture's name, source, destination (a position or a rectangle),
	/// rotation, origin, scale, colour, effects, depth and the corner colours (`-` for a plain sprite).
	private static string Canon(string name, Rectangle? src, string dst, float rotation, Vector2 origin, Vector2 scale, Color color,
		SpriteEffects effects, float depth, Color[] corners)
	{
		string s = src.HasValue ? src.Value.X + "," + src.Value.Y + "," + src.Value.Width + "," + src.Value.Height : "-";
		string k = "-";
		if (corners != null)
		{
			var parts = new List<string>();
			foreach (Color c in corners) { parts.Add(c.R.ToString(CultureInfo.InvariantCulture)); parts.Add(c.G.ToString(CultureInfo.InvariantCulture)); parts.Add(c.B.ToString(CultureInfo.InvariantCulture)); parts.Add(c.A.ToString(CultureInfo.InvariantCulture)); }
			k = string.Join(",", parts);
		}
		return name + "|" + s + "|" + dst + "|" + Bits(rotation) + "|" + BitsV(origin) + "|" + BitsV(scale) + "|" + C(color).Trim('[', ']')
			+ "|" + (int)effects + "|" + Bits(depth) + "|" + k;
	}

	private static string CanonPos(Vector2 position) => "p:" + BitsV(position);
	private static string CanonRect(Rectangle r) => "r:" + r.X + "," + r.Y + "," + r.Width + "," + r.Height;

	private static void Line(string caller, string shape, Texture2D texture, string dst, Rectangle? src, Color color,
		float rotation, Vector2 origin, Vector2 scale, SpriteEffects effects, float depth, string canonDst, Color[] corners = null)
	{
		string name = NameOf(texture);
		Digest(Canon(name, src, canonDst, rotation, origin, scale, color, effects, depth, corners), caller);
		if (Suspend) return;
		try
		{
			if (_writer == null) _writer = new StreamWriter(Path, false) { AutoFlush = true };
			string cornerJson = corners == null ? "" : ",\"corners\":[" + C(corners[0]) + "," + C(corners[1]) + "," + C(corners[2]) + "," + C(corners[3]) + "]";
			_jsonCount++;
			_writer.WriteLine("{\"seq\":" + (++_seq) + ",\"caller\":\"" + caller + "\",\"shape\":\"" + shape
				+ "\",\"tex\":\"" + name + "\",\"tex_size\":[" + texture.Width + "," + texture.Height + "]"
				+ ",\"src\":" + RN(src) + ",\"dst\":" + dst + ",\"rot\":" + F(rotation) + ",\"origin\":" + V(origin)
				+ ",\"scale\":" + V(scale) + ",\"color\":" + C(color) + ",\"fx\":" + (int)effects
				+ ",\"depth\":" + F(depth) + ",\"blend\":\"" + CurrentBlend + "\",\"shader\":" + CurrentShader + cornerJson + "}");
		}
		catch (Exception e)
		{
			Console.Error.WriteLine("[DRAW_RECORD] write failed: " + e.Message);
		}
	}

	public static void Draw(SpriteBatch sb, Texture2D texture, Vector2 position, Rectangle? sourceRectangle, Color color,
		float rotation, Vector2 origin, Vector2 scale, SpriteEffects effects, float layerDepth, [CallerMemberName] string caller = null)
	{
		if (On) Line(caller, "pos+src+rot+origin+vscale", texture, V(position), sourceRectangle, color, rotation, origin, scale, effects, layerDepth, CanonPos(position));
		sb.Draw(texture, position, sourceRectangle, color, rotation, origin, scale, effects, layerDepth);
	}

	public static void Draw(SpriteBatch sb, Texture2D texture, Vector2 position, Rectangle? sourceRectangle, Color color,
		float rotation, Vector2 origin, float scale, SpriteEffects effects, float layerDepth, [CallerMemberName] string caller = null)
	{
		if (On) Line(caller, "pos+src+rot+origin+fscale", texture, V(position), sourceRectangle, color, rotation, origin, new Vector2(scale, scale), effects, layerDepth, CanonPos(position));
		sb.Draw(texture, position, sourceRectangle, color, rotation, origin, scale, effects, layerDepth);
	}

	public static void Draw(SpriteBatch sb, Texture2D texture, Rectangle destinationRectangle, Rectangle? sourceRectangle, Color color,
		float rotation, Vector2 origin, SpriteEffects effects, float layerDepth, [CallerMemberName] string caller = null)
	{
		if (On) Line(caller, "dstrect+src+rot+origin", texture, R(destinationRectangle), sourceRectangle, color, rotation, origin, Vector2.One, effects, layerDepth, CanonRect(destinationRectangle));
		sb.Draw(texture, destinationRectangle, sourceRectangle, color, rotation, origin, effects, layerDepth);
	}

	/// Plan 69 (7f3): `SpriteBatch.Draw(texture, position, sourceRectangle, color)`: rotation 0, origin 0, scale 1, depth 0.
	public static void Draw(SpriteBatch sb, Texture2D texture, Vector2 position, Rectangle? sourceRectangle, Color color, [CallerMemberName] string caller = null)
	{
		if (On) Line(caller, "pos+src", texture, V(position), sourceRectangle, color, 0f, Vector2.Zero, Vector2.One, SpriteEffects.None, 0f, CanonPos(position));
		sb.Draw(texture, position, sourceRectangle, color);
	}

	/// `SpriteBatch.Draw(texture, position, color)` (plan 70, 8a: the UI's plain sprite draws, no source rectangle).
	public static void Draw(SpriteBatch sb, Texture2D texture, Vector2 position, Color color, [CallerMemberName] string caller = null)
	{
		if (On) Line(caller, "pos", texture, V(position), null, color, 0f, Vector2.Zero, Vector2.One, SpriteEffects.None, 0f, CanonPos(position));
		sb.Draw(texture, position, color);
	}

	/// Plan 69 (7f3): `SpriteBatch.Draw(texture, destinationRectangle, color)`: a fill of one rectangle.
	public static void Draw(SpriteBatch sb, Texture2D texture, Rectangle destinationRectangle, Color color, [CallerMemberName] string caller = null)
	{
		if (On) Line(caller, "dstrect", texture, R(destinationRectangle), null, color, 0f, Vector2.Zero, Vector2.One, SpriteEffects.None, 0f, CanonRect(destinationRectangle));
		sb.Draw(texture, destinationRectangle, color);
	}

	// Plan 70 (8b-prep, the UI recorder; `tools/rewriter --mode ui-record`). The UI draws: the layer marks, the rectangle sprite
	// overload, and the text shim (ReLogic's DynamicSpriteFontExtensionMethods.DrawString, the two overloads the UI uses). Each
	// shim forwards to the same call with the same arguments, in the same order. With DRAW_RECORD unset nothing is written.
	// Layer marks: {"layer":"<name>"}, written at the start of each DrawInterface* method of Main; the draws after it, up to
	// the next mark, belong to that layer. Text lines: {"seq","caller","shape":"text","font","text","dst","color","rot",
	// "origin","scale","fx","depth","blend"} (floats with the "R" format, the colour as [r,g,b,a]).
	private static readonly Dictionary<object, string> FontNames = new Dictionary<object, string>();

	private static string JsonStr(string s)
	{
		if (s == null) return "null";
		var sb = new StringBuilder("\"");
		foreach (char ch in s)
		{
			if (ch == '"') sb.Append("\\\"");
			else if (ch == '\\') sb.Append("\\\\");
			else if (ch < 0x20) sb.Append("\\u").Append(((int)ch).ToString("x4", CultureInfo.InvariantCulture));
			else sb.Append(ch);
		}
		return sb.Append('"').ToString();
	}

	/// The FontAssets name of a font (by reference), or "font?" for a font that is not one of them. Rescans on a miss, since
	/// a font may load after the last scan.
	private static string FontName(object font)
	{
		if (font == null) return "null";
		string name;
		if (FontNames.TryGetValue(font, out name)) return name;
		foreach (var f in typeof(Terraria.GameContent.FontAssets).GetFields(System.Reflection.BindingFlags.Public | System.Reflection.BindingFlags.Static))
		{
			try
			{
				object asset = f.GetValue(null);
				if (asset == null) continue;
				// Plan 70 (8b4): an array of font assets (FontAssets.CombatText) names its elements <field><index>.
				var elements = asset as System.Collections.IList;
				if (elements != null)
				{
					for (int i = 0; i < elements.Count; i++)
					{
						object el = elements[i];
						if (el == null) continue;
						var eprop = el.GetType().GetProperty("Value");
						object evalue = eprop == null ? null : eprop.GetValue(el, null);
						if (evalue != null && !FontNames.ContainsKey(evalue)) FontNames[evalue] = f.Name + i;
					}
					continue;
				}
				var prop = asset.GetType().GetProperty("Value");
				object value = prop == null ? null : prop.GetValue(asset, null);
				if (value != null && !FontNames.ContainsKey(value)) FontNames[value] = f.Name;
			}
			catch (Exception) { }
		}
		return FontNames.TryGetValue(font, out name) ? name : "font?";
	}

	/// plan 70 (ui-record): a layer mark (see above).
	public static void Layer(string name)
	{
		if (!On) return;
		try
		{
			if (_writer == null) _writer = new StreamWriter(Path, false) { AutoFlush = true };
			_writer.WriteLine("{\"layer\":" + JsonStr(name) + "}");
		}
		catch (Exception e)
		{
			Console.Error.WriteLine("[DRAW_RECORD] write failed: " + e.Message);
		}
	}

	// Plan 70 (8b4 slice 4): with DRAW_RECORD_GLYPHS=1 each text row is followed by the glyph rows of the SpriteBatch.Draw calls
	// that DynamicSpriteFont.InternalDrawFast makes for it (shape "glyph", tex "Font/<FontAssets field>", the glyph's page size and
	// rectangle, the drawn position, the text row's colour and scale), and the text row carries its UTF-16 units as hex ("units"),
	// since a JSON string cannot hold a lone surrogate. The glyph rows come from ReLogic's DrawCustomFast, the line-for-line twin of
	// InternalDrawFast (ReLogic.dll), on `position - origin * scale`; the SpriteBatch.Draw calls inside ReLogic cannot be hooked
	// without rewriting it. Only the rotation-0, no-effects path (the one every UI text row takes) is written; another row is
	// marked {"glyph_skipped":1}. Nothing is written without the variable, so the other records are unchanged.
	private static readonly bool Glyphs = Environment.GetEnvironmentVariable("DRAW_RECORD_GLYPHS") == "1";

	private static string Units(string text)
	{
		var sb = new StringBuilder();
		foreach (char ch in text) sb.Append(((int)ch).ToString("x4", CultureInfo.InvariantCulture));
		return sb.ToString();
	}

	private static void GlyphRows(string caller, DynamicSpriteFont font, string text, Vector2 position, Color color, float rotation, Vector2 origin,
		Vector2 scale, SpriteEffects fx, float depth)
	{
		if (!On || !Glyphs) return;
		if (rotation != 0f || fx != SpriteEffects.None)
		{
			if (_writer == null) _writer = new StreamWriter(Path, false) { AutoFlush = true };
			_writer.WriteLine("{\"glyph_skipped\":1}");
			return;
		}
		string name = "Font/" + FontName(font);
		font.DrawCustomFast((Texture2D tex, Vector2 p, Rectangle rect, Vector2 sc) =>
		{
			Names[tex] = name;
			Line(caller, "glyph", tex, V(p), rect, color, 0f, Vector2.Zero, sc, SpriteEffects.None, depth, CanonPos(p));
		}, text, position - origin * scale, scale);
	}

	private static void TextLine(string caller, object font, string text, Vector2 pos, Color color, float rot, Vector2 origin, Vector2 scale,
		SpriteEffects fx, float depth)
	{
		if (!On) return;
		try
		{
			if (_writer == null) _writer = new StreamWriter(Path, false) { AutoFlush = true };
			_writer.WriteLine("{\"seq\":" + (++_seq) + ",\"caller\":\"" + caller + "\",\"shape\":\"text\",\"font\":" + JsonStr(FontName(font))
				+ ",\"text\":" + JsonStr(text) + (Glyphs ? ",\"units\":\"" + Units(text) + "\"" : "") + ",\"dst\":" + V(pos) + ",\"color\":" + C(color) + ",\"rot\":" + F(rot) + ",\"origin\":" + V(origin)
				+ ",\"scale\":" + V(scale) + ",\"fx\":" + (int)fx + ",\"depth\":" + F(depth) + ",\"blend\":\"" + CurrentBlend + "\"}");
			_jsonCount++;
		}
		catch (Exception e)
		{
			Console.Error.WriteLine("[DRAW_RECORD] write failed: " + e.Message);
		}
	}

	/// The text shim for ReLogic's DrawString(SpriteBatch, DynamicSpriteFont, string, Vector2, Color, float, Vector2, float, SpriteEffects, float, Vector2[], Color[]).
	public static void Text(SpriteBatch sb, DynamicSpriteFont font, string text, Vector2 position, Color color, float rotation, Vector2 origin,
		float scale, SpriteEffects effects, float layerDepth, Vector2[] offsets, Color[] colors, [CallerMemberName] string caller = null)
	{
		if (On) { TextLine(caller, font, text, position, color, rotation, origin, new Vector2(scale, scale), effects, layerDepth); GlyphRows(caller, font, text, position, color, rotation, origin, new Vector2(scale, scale), effects, layerDepth); }
		DynamicSpriteFontExtensionMethods.DrawString(sb, font, text, position, color, rotation, origin, scale, effects, layerDepth, offsets, colors);
	}

	/// The text shim for ReLogic's DrawString(SpriteBatch, DynamicSpriteFont, string, Vector2, Color) (plan 70, 8a: the UI's plain labels).
	public static void Text(SpriteBatch sb, DynamicSpriteFont font, string text, Vector2 position, Color color, [CallerMemberName] string caller = null)
	{
		if (On) { TextLine(caller, font, text, position, color, 0f, Vector2.Zero, Vector2.One, SpriteEffects.None, 0f); GlyphRows(caller, font, text, position, color, 0f, Vector2.Zero, Vector2.One, SpriteEffects.None, 0f); }
		DynamicSpriteFontExtensionMethods.DrawString(sb, font, text, position, color);
	}

	/// The text shim for ReLogic's DrawString(SpriteBatch, DynamicSpriteFont, string, Vector2, Color, float, Vector2, Vector2, SpriteEffects, float).
	public static void Text(SpriteBatch sb, DynamicSpriteFont font, string text, Vector2 position, Color color, float rotation, Vector2 origin,
		Vector2 scale, SpriteEffects effects, float layerDepth, [CallerMemberName] string caller = null)
	{
		if (On) { TextLine(caller, font, text, position, color, rotation, origin, scale, effects, layerDepth); GlyphRows(caller, font, text, position, color, rotation, origin, scale, effects, layerDepth); }
		DynamicSpriteFontExtensionMethods.DrawString(sb, font, text, position, color, rotation, origin, scale, effects, layerDepth);
	}

	/// `SpriteBatch.Draw(texture, destinationRectangle, sourceRectangle, color)`: a rectangle destination, the source and colour.
	public static void Draw(SpriteBatch sb, Texture2D texture, Rectangle destinationRectangle, Rectangle? sourceRectangle, Color color, [CallerMemberName] string caller = null)
	{
		if (On) Line(caller, "dstrect+src", texture, R(destinationRectangle), sourceRectangle, color, 0f, Vector2.Zero, Vector2.One, SpriteEffects.None, 0f, CanonRect(destinationRectangle));
		sb.Draw(texture, destinationRectangle, sourceRectangle, color);
	}

	/// Plan 69 (7f3): `TileBatch.Draw(texture, position, sourceRectangle, colors, origin, scale, effects)`, the quads of the
	/// background's dirt and old-texture layers (vanilla's `VertexColors`: top left, top right, bottom left, bottom right).
	public static void DrawTile(TileBatch tb, Texture2D texture, Vector2 position, Rectangle sourceRectangle, VertexColors colors,
		Vector2 origin = default(Vector2), float scale = 1f, SpriteEffects effects = SpriteEffects.None, [CallerMemberName] string caller = null)
	{
		if (On)
		{
			var corners = new[] { colors.TopLeftColor, colors.TopRightColor, colors.BottomLeftColor, colors.BottomRightColor };
			Line(caller, "tile", texture, V(position), sourceRectangle, Color.White, 0f, origin, new Vector2(scale, scale), effects, 0f, CanonPos(position), corners);
		}
		tb.Draw(texture, position, sourceRectangle, colors, origin, scale, effects);
	}
}
