// Pictures (.rawimg to .png), sounds (.ogg, .mp3 and .wav to the 16-bit .wav of the port, by ffmpeg) and the texts of a mod (.hjson).
using System.Text.RegularExpressions; using System; using System.Buffers.Binary; using System.Collections.Generic; using System.Diagnostics; using System.IO; using System.IO.Compression; using System.Linq; using System.Text;

static class Media
{
	/// One, the width, the height, and the points as red, green, blue, alpha. The colors may be multiplied with the alpha; a .png has them as they are.
	public static (int W, int H, byte[] Rgba) Raw(byte[] b, bool multiplied)
	{
		int w = BinaryPrimitives.ReadInt32LittleEndian(b.AsSpan(4)), h = BinaryPrimitives.ReadInt32LittleEndian(b.AsSpan(8));
		if (BinaryPrimitives.ReadInt32LittleEndian(b) != 1 || w < 1 || h < 1 || b.Length != 12 + (long)w * h * 4) throw new InvalidDataException("not a picture of tModLoader");
		byte[] p = b[12..];
		if (multiplied) for (int i = 0; i < p.Length; i += 4) { int a = p[i + 3]; if (a is > 0 and < 255) for (int c = 0; c < 3; c++) p[i + c] = (byte)Math.Min(255, (p[i + c] * 255 + a / 2) / a); }
		return (w, h, p);
	}
	/// Whether the pictures of a mod can be multiplied: then no color is above its alpha, in none of them.
	public static bool Multiplied(IEnumerable<byte[]> all) => all.All(b => { for (int i = 12; i + 3 < b.Length; i += 4) if (b[i] > b[i + 3] || b[i + 1] > b[i + 3] || b[i + 2] > b[i + 3]) return false; return true; });
	public static byte[] Png(int w, int h, byte[] rgba)
	{
		var o = new MemoryStream(); o.Write(new byte[] { 0x89, 0x50, 0x4e, 0x47, 13, 10, 26, 10 });
		void Part(string name, byte[] d)
		{
			byte[] n = Encoding.ASCII.GetBytes(name).Concat(d).ToArray(); Span<byte> four = stackalloc byte[4];
			BinaryPrimitives.WriteInt32BigEndian(four, d.Length); o.Write(four); o.Write(n); BinaryPrimitives.WriteUInt32BigEndian(four, Crc(n)); o.Write(four);
		}
		byte[] head = new byte[13]; BinaryPrimitives.WriteInt32BigEndian(head, w); BinaryPrimitives.WriteInt32BigEndian(head.AsSpan(4), h); head[8] = 8; head[9] = 6;
		var z = new MemoryStream(); using (var d = new ZLibStream(z, CompressionLevel.Optimal)) for (int y = 0; y < h; y++) { d.WriteByte(0); d.Write(rgba, y * w * 4, w * 4); }
		Part("IHDR", head); Part("IDAT", z.ToArray()); Part("IEND", Array.Empty<byte>()); return o.ToArray();
	}
	static uint Crc(byte[] b) { uint c = ~0u; foreach (byte x in b) { c ^= x; for (int k = 0; k < 8; k++) c = (c & 1) != 0 ? c >> 1 ^ 0xEDB88320 : c >> 1; } return ~c; }

	/// Of a .png its size.
	public static (int W, int H) Size(byte[] png) => (BinaryPrimitives.ReadInt32BigEndian(png.AsSpan(16)), BinaryPrimitives.ReadInt32BigEndian(png.AsSpan(20)));

	public static string Wav(byte[] sound, string end, string to)
	{
		string from = Path.GetTempFileName();
		try
		{
			File.WriteAllBytes(from, sound); Directory.CreateDirectory(Path.GetDirectoryName(to));
			var i = new ProcessStartInfo("ffmpeg") { RedirectStandardError = true };
			foreach (string a in new[] { "-nostdin", "-v", "error", "-y", "-i", from, "-map", "0:a:0", "-c:a", "pcm_s16le", "-ac", "2", "-ar", "44100", "-map_metadata", "-1", "-fflags", "+bitexact", to }) i.ArgumentList.Add(a);
			using var p = Process.Start(i); string said = p.StandardError.ReadToEnd(); p.WaitForExit();
			return p.ExitCode == 0 ? null : "ffmpeg: " + said.Trim().Split('\n').Last();
		}
		catch (System.ComponentModel.Win32Exception) { return "ffmpeg is not installed"; }
		finally { File.Delete(from); }
	}

	/// Without the marks for colors and pictures (`[c/FF0000:Red]`, `[i:23]`), and with a dash for the arrows the game's letters lack.
	public static string Plain(string s) => Regex.Replace(Regex.Replace(Regex.Replace(s ?? "", @"\[c/[^\]:]*:([^\]]*)\]", "$1"), @"\[i(/[^\]:]*)?:[^\]]*\]", ""), "[▸▶►➤➔→‣]", "-").Trim();

	/// With the marks for colors, which the port's letters know too.
	public static string Shown(string s) => Regex.Replace(s ?? "", "[▸▶►➤➔→‣]", "-").Trim();

	/// The English texts by their whole keys (`Mods.NAME.Items.Blade.DisplayName`).
	public static Dictionary<string, string> Texts(TmodFile t)
	{
		var all = new Dictionary<string, string>();
		foreach (var f in t.Files.Keys.Where(k => k.EndsWith(".hjson") && k.Contains("en-US")).Select(k => KeyValuePair.Create(k, t.Files[k])))
		{
			// What stands in front of all its keys is in its name: en-US_Mods.NAME.hjson, en-US/Mods.NAME.Items.hjson.
			string n = f.Key[(f.Key.IndexOf("en-US") + 5)..^6].TrimStart('_', '/').Replace('/', '.');
			new Hjson(Encoding.UTF8.GetString(f.Value).TrimStart('\uFEFF'), all).Object(n);
		}
		return all;
	}
}

/// As much of Hjson as texts need: objects, keys with dots, bare, quoted and ''' texts, comments.
class Hjson
{
	readonly string s; readonly Dictionary<string, string> to; int i;
	public Hjson(string text, Dictionary<string, string> into) { s = text.Replace("\r\n", "\n"); to = into; }
	void Space()
	{
		while (i < s.Length)
			if (char.IsWhiteSpace(s[i]) || s[i] == ',') i++;
			else if (s[i] == '#' || string.CompareOrdinal(s, i, "//", 0, 2) == 0) { while (i < s.Length && s[i] != '\n') i++; }
			else if (string.CompareOrdinal(s, i, "/*", 0, 2) == 0) { int e = s.IndexOf("*/", i + 2); i = e < 0 ? s.Length : e + 2; }
			else return;
	}
	string Quoted()
	{
		char q = s[i++]; var b = new StringBuilder();
		while (i < s.Length && s[i] != q)
			if (s[i] == '\\' && i + 1 < s.Length)
			{
				char c = s[i + 1]; i += 2;
				if (c == 'u' && i + 4 <= s.Length) { b.Append((char)Convert.ToInt32(s.Substring(i, 4), 16)); i += 4; } else b.Append(c switch { 'n' => '\n', 't' => '\t', 'r' => '\r', _ => c });
			}
			else b.Append(s[i++]);
		i++; return b.ToString();
	}
	public void Object(string before)
	{
		Space(); if (i < s.Length && s[i] == '{') i++;
		for (Space(); i < s.Length && s[i] != '}'; Space())
		{
			string key; if (s[i] is '"' or '\'') { key = Quoted(); Space(); } else { int e = s.IndexOf(':', i); if (e < 0) { i = s.Length; return; } key = s[i..e].Trim(); i = e; }
			if (i < s.Length && s[i] == ':') i++;
			while (i < s.Length && s[i] is ' ' or '\t') i++;
			string whole = before.Length > 0 ? before + "." + key : key;
			int at = i; Space(); if (i < s.Length && s[i] == '{') { Object(whole); continue; }
			if (string.CompareOrdinal(s, i, "'''", 0, 3) == 0) { to[whole] = Long(); continue; }
			i = at;
			if (i < s.Length && s[i] is '"' or '\'') { to[whole] = Quoted(); continue; }
			int end = s.IndexOf('\n', i); if (end < 0) end = s.Length; to[whole] = s[i..end].Trim(); i = end;
		}
		i++;
	}
	string Long()
	{
		int line = s.LastIndexOf('\n', i) + 1, deep = i - line; i += 3; int e = s.IndexOf("'''", i); if (e < 0) e = s.Length;
		var l = s[i..e].Split('\n').ToList(); i = Math.Min(s.Length, e + 3);
		if (l[0].Trim() == "") l.RemoveAt(0); if (l.Count > 0 && l[^1].Trim() == "") l.RemoveAt(l.Count - 1);
		return string.Join("\n", l.Select(x => { int k = 0; while (k < deep && k < x.Length && char.IsWhiteSpace(x[k])) k++; return x[k..].TrimEnd(); }));
	}
}
