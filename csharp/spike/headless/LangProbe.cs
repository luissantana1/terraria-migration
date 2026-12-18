// plan 70, 8b5: the vanilla localisation probe. Run with LANG_OUT=<folder> (the dump folder) and LANG_BATTERY=<lang_battery.tsv>
// (the operation list, the same file the Rust test reads). Probe only: the game object is constructed so that vanilla's statics
// exist (as the other probes), nothing is run and no window is opened. Everything is printed as text files in LANG_OUT:
//   tables_json.tsv   the table after the English files are loaded (LanguageManager, vanilla's own loader and ProcessCopy)
//   categories.tsv    _categoryGroupedKeys (category, index, name)
//   variations.tsv    _textVariations (key, variant, value)
//   resources.txt     the en-US manifest resource names in GetManifestResourceNames order
//   tables_init.tsv   the same table after Lang.InitializeLegacyLocalization (the name caches create missing keys, vanilla's GetText)
//   idfields.tsv      the static fields of ItemID, NPCID, ProjectileID, BuffID, PrefixID, EmoteID with their type and value
//   names.tsv         ItemID/NPCID.FromNetId for the negative net ids, Lang.GetItemName, GetNPCName, GetProjectileName, GetBuffName, GetBuffDescription, prefix, emoji, per id
//   maplegend.tsv     the map legend names (tile, style, text), Lang.GetMapObjectName per MapHelper.TileToLookup (plan 72 item 4)
//   battery.tsv       one line per operation of LANG_BATTERY (see the list below)
// Values are escaped (see Esc): backslash, newline, carriage return and tab are written as \\ \n \r \t, other controls as \uXXXX.
// Line prefix: none. Each file is UTF-8 without BOM.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Text;
using System.Text.RegularExpressions;
using Terraria.GameContent.UI;
using Terraria.Map;
using Terraria.ID;
using Terraria.Localization;
using Terraria.Utilities;

namespace Terraria.PortDiag;

public class LangBatteryObj
{
	public string PlayerName { get; set; }
	public int Count { get; set; }
	public bool Day { get; set; }
}

public static class LangProbeProgram
{
	private static readonly UTF8Encoding Utf8 = new UTF8Encoding(false);

	[STAThread]
	private static void Main()
	{
		string save = Path.Combine(Environment.CurrentDirectory, "save");
		Directory.CreateDirectory(save);
		Program.SavePath = save;
		AppDomain.CurrentDomain.AssemblyResolve += (object sender, ResolveEventArgs sargs) =>
		{
			string resourceName = new AssemblyName(sargs.Name).Name + ".dll";
			string text = Array.Find(typeof(Program).Assembly.GetManifestResourceNames(), (string element) => element.EndsWith(resourceName));
			if (text == null) return null;
			using Stream stream = Assembly.GetExecutingAssembly().GetManifestResourceStream(text);
			byte[] array = new byte[stream.Length];
			stream.Read(array, 0, array.Length);
			return Assembly.Load(array);
		};
		string outDir = Environment.GetEnvironmentVariable("LANG_OUT") ?? Path.Combine(Environment.CurrentDirectory, "lang-out");
		string battery = Environment.GetEnvironmentVariable("LANG_BATTERY");
		Directory.CreateDirectory(outDir);
		RunGame(outDir, battery);
	}

	// Separate method: the Main base type of DrawProbeGame must load after the resolver above is registered (as the layout probe).
	[System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining)]
	private static void RunGame(string outDir, string battery)
	{
		// Constructing the game creates vanilla's Main instance (the same as the other probes); it is not run.
		using (var game = new DrawProbeGame())
		{
			Run(outDir, battery);
		}
	}

	public static string Esc(string s)
	{
		if (s == null) return "<null>";
		var sb = new StringBuilder();
		foreach (char c in s)
		{
			switch (c)
			{
				case '\\': sb.Append("\\\\"); break;
				case '\n': sb.Append("\\n"); break;
				case '\r': sb.Append("\\r"); break;
				case '\t': sb.Append("\\t"); break;
				default:
					if (c < 0x20) sb.Append("\\u" + ((int)c).ToString("x4"));
					else sb.Append(c);
					break;
			}
		}
		return sb.ToString();
	}

	private static void Write(string path, IEnumerable<string> lines)
	{
		File.WriteAllText(path, string.Join("\n", lines) + "\n", Utf8);
	}

	private static Dictionary<string, LocalizedText> Table()
	{
		var f = typeof(LanguageManager).GetField("_localizedTexts", BindingFlags.NonPublic | BindingFlags.Instance);
		return (Dictionary<string, LocalizedText>)f.GetValue(LanguageManager.Instance);
	}

	private static string Kind(LocalizedText t)
	{
		var f = typeof(LocalizedText).GetField("_value", BindingFlags.NonPublic | BindingFlags.Instance);
		object v = f.GetValue(t);
		return v != null && v.GetType().Name == "VariableText" ? "V" : "S";
	}

	private static void DumpTable(string path)
	{
		var lines = new List<string>();
		int i = 0;
		foreach (var kv in Table())
		{
			lines.Add(i + "\t" + Esc(kv.Key) + "\t" + Kind(kv.Value) + "\t" + Esc(kv.Value.UnformattedValue));
			i++;
		}
		Write(path, lines);
	}

	private static void Run(string outDir, string battery)
	{
		LanguageManager.Instance.SetLanguage(GameCulture.DefaultCulture);
		DumpTable(Path.Combine(outDir, "tables_json.tsv"));

		var cats = new List<string>();
		var catField = typeof(LanguageManager).GetField("_categoryGroupedKeys", BindingFlags.NonPublic | BindingFlags.Instance);
		var catDict = (Dictionary<string, List<string>>)catField.GetValue(LanguageManager.Instance);
		foreach (var kv in catDict)
			for (int i = 0; i < kv.Value.Count; i++)
				cats.Add(Esc(kv.Key) + "\t" + i + "\t" + Esc(kv.Value[i]));
		Write(Path.Combine(outDir, "categories.tsv"), cats);

		var vars = new List<string>();
		var varField = typeof(LanguageManager).GetField("_textVariations", BindingFlags.NonPublic | BindingFlags.Instance);
		var varDict = (Dictionary<string, Dictionary<string, string>>)varField.GetValue(LanguageManager.Instance);
		foreach (var kv in varDict)
			foreach (var v in kv.Value)
				vars.Add(Esc(kv.Key) + "\t" + Esc(v.Key) + "\t" + Esc(v.Value));
		Write(Path.Combine(outDir, "variations.tsv"), vars);

		var res = typeof(Program).Assembly.GetManifestResourceNames()
			.Where(n => n.StartsWith("Terraria.Localization.Content.en-US") && n.EndsWith(".json")).ToList();
		Write(Path.Combine(outDir, "resources.txt"), res);

		Lang.InitializeLegacyLocalization();
		DumpTable(Path.Combine(outDir, "tables_init.tsv"));

		var ids = new List<string>();
		foreach (Type t in new[] { typeof(ItemID), typeof(NPCID), typeof(ProjectileID), typeof(BuffID), typeof(PrefixID), typeof(EmoteID) })
		{
			foreach (FieldInfo f in t.GetFields(BindingFlags.Static | BindingFlags.Public))
			{
				string val = "";
				object raw = f.GetValue(null);
				if (raw is IConvertible && !(raw is string) && !(raw is bool) && !(raw is char))
					val = Convert.ToInt64(raw).ToString(CultureInfo.InvariantCulture);
				ids.Add(t.Name + "\t" + f.Name + "\t" + f.FieldType.Name + "\t" + val);
			}
		}
		Write(Path.Combine(outDir, "idfields.tsv"), ids);

		var names = new List<string>();
		int itemCount = Convert.ToInt32(typeof(ItemID).GetField("Count").GetValue(null));
		int npcCount = Convert.ToInt32(typeof(NPCID).GetField("Count").GetValue(null));
		int projCount = Convert.ToInt32(typeof(ProjectileID).GetField("Count").GetValue(null));
		int buffCount = Convert.ToInt32(typeof(BuffID).GetField("Count").GetValue(null));
		int prefixCount = Convert.ToInt32(typeof(PrefixID).GetField("Count").GetValue(null));
		int emojiCount = Convert.ToInt32(typeof(EmoteID).GetField("Count").GetValue(null));
		names.Add("counts\titem=" + itemCount + "\tnpc=" + npcCount + "\tproj=" + projCount + "\tbuff=" + buffCount + "\tprefix=" + prefixCount + "\temoji=" + emojiCount);
		for (int i = 0; i < itemCount; i++) names.Add("item\t" + i + "\t" + Tx(Lang.GetItemName(i)));
		for (int i = -65; i < npcCount; i++) names.Add("npc\t" + i + "\t" + Tx(Lang.GetNPCName(i)));
		for (int i = 0; i < projCount; i++) names.Add("proj\t" + i + "\t" + Tx(Lang.GetProjectileName(i)));
		for (int i = 0; i < buffCount; i++) names.Add("buff\t" + i + "\t" + Esc(Lang.GetBuffName(i)) + "\t" + Esc(Lang.GetBuffDescription(i)));
		for (int i = 0; i < prefixCount; i++) names.Add("prefix\t" + i + "\t" + Tx(Lang.prefix[i]));
		for (int i = 0; i < emojiCount; i++) names.Add("emoji\t" + i + "\t" + Tx(Lang.GetEmojiName(i)));
		for (int i = 1; i < itemCount; i++)
			for (int p = 1; p < prefixCount; p++)
			{
				if (i % 37 == 0 || p % 11 == 0 || i == 1)
					names.Add("affix\t" + i + "\t" + p + "\t" + Esc(Lang.GetPrefixedItemName(i, p)));
			}
		for (int i = -200; i < 0; i++) names.Add("itemneg\t" + i + "\t" + Tx(Lang.GetItemName(i)));
		for (int i = -1000; i < 0; i++) names.Add("itemnet\t" + i + "\t" + ItemID.FromNetId((short)i));
		for (int i = -65; i < 0; i++) names.Add("npcnet\t" + i + "\t" + NPCID.FromNetId(i));
		Write(Path.Combine(outDir, "names.tsv"), names);

		// Plan 72, 10a.6 follow-up (item 4, user decision 4): the map legend (Lang.GetMapObjectName) per tile and option, after
		// MapHelper.Initialize (its last call is Lang.BuildMapAtlas, which fills the legend). One line per non-empty name:
		// tile, style (the option; MapHelper.TileToLookup(tile, style) is the legend index), the escaped text.
		MapHelper.Initialize();
		var legend = new List<string>();
		int[] optionCounts = (int[])typeof(MapHelper).GetField("tileOptionCounts", BindingFlags.Public | BindingFlags.Static).GetValue(null);
		for (int tile = 0; tile < optionCounts.Length; tile++)
			for (int style = 0; style < optionCounts[tile]; style++)
			{
				string text = Lang.GetMapObjectName(MapHelper.TileToLookup(tile, style));
				if (!string.IsNullOrEmpty(text)) legend.Add(tile + "\t" + style + "\t" + Esc(text));
			}
		Write(Path.Combine(outDir, "maplegend.tsv"), legend);

		if (!string.IsNullOrEmpty(battery)) RunBattery(battery, Path.Combine(outDir, "battery.tsv"));
	}

	private static string Tx(LocalizedText t)
	{
		return "key=" + Esc(t.Key) + "\tvalue=" + Esc(t.Value) + "\tunf=" + Esc(t.UnformattedValue);
	}

	// ---- battery -------------------------------------------------------------------------------------------------------------

	private static object ParseArg(string a)
	{
		// i:<int>  s:<string>  b:<0|1>  k:<key> (a nested NetworkText.FromKey)  l:<text> (a nested FromLiteral)
		if (a.StartsWith("i:")) return int.Parse(a.Substring(2), CultureInfo.InvariantCulture);
		if (a.StartsWith("s:")) return a.Substring(2);
		if (a.StartsWith("b:")) return a.Substring(2) == "1";
		if (a.StartsWith("k:")) return NetworkText.FromKey(a.Substring(2));
		if (a.StartsWith("l:")) return NetworkText.FromLiteral(a.Substring(2));
		throw new FormatException("arg " + a);
	}

	// name=value pairs for the lookup and the conditions: the same typed arguments as ParseArg.
	private static Dictionary<string, object> ParseNamed(string[] parts, int from)
	{
		var d = new Dictionary<string, object>();
		for (int i = from; i < parts.Length; i++)
		{
			int eq = parts[i].IndexOf('=');
			d[parts[i].Substring(0, eq)] = ParseArg(parts[i].Substring(eq + 1));
		}
		return d;
	}

	private static string Show(object o)
	{
		if (o == null) return "<null>";
		if (o is NetworkText nt) return "nt(" + Esc(nt.ToString()) + ")";
		if (o is bool b) return b ? "true" : "false";
		if (o is int i) return i.ToString(CultureInfo.InvariantCulture);
		return Esc(o.ToString());
	}

	private static string Hex(NetworkText nt)
	{
		using var ms = new MemoryStream();
		using (var w = new BinaryWriter(ms, Encoding.UTF8, true)) nt.Serialize(w);
		byte[] b = ms.ToArray();
		return BitConverter.ToString(b).Replace("-", "").ToLowerInvariant();
	}

	private static void RunBattery(string specPath, string outPath)
	{
		// The globals are vanilla's own; the battery clears them so that the results depend on the tables and the arguments only
		// (the global substitutions read the world and the players, which the port's caller supplies).
		var gf = typeof(Lang).GetField("_globalSubstitutions", BindingFlags.NonPublic | BindingFlags.Static);
		((System.Collections.IDictionary)gf.GetValue(null)).Clear();
		Terraria.Main.rand = new UnifiedRandom(20261211);
		var lines = new List<string>();
		var obj = new LangBatteryObj { PlayerName = "Tester", Count = 3, Day = true };
		foreach (string raw in File.ReadAllLines(specPath, Utf8))
		{
			if (raw.Length == 0 || raw.StartsWith("#")) continue;
			string[] p = raw.Split('\t');
			string op = p[0];
			string outLine;
			try
			{
				switch (op)
				{
					case "GET": outLine = Esc(Language.GetTextValue(p[1])); break;
					case "GETV":
					{
						var args = p.Skip(2).Select(ParseArg).ToArray();
						outLine = Esc(Language.GetTextValue(p[1], args));
						break;
					}
					case "GETV1": outLine = Esc(Language.GetTextValue(p[1], ParseArg(p[2]))); break;
					case "GETV2": outLine = Esc(Language.GetTextValue(p[1], ParseArg(p[2]), ParseArg(p[3]))); break;
					case "GETV3": outLine = Esc(Language.GetTextValue(p[1], ParseArg(p[2]), ParseArg(p[3]), ParseArg(p[4]))); break;
					case "WITH": outLine = Esc(Language.GetTextValueWith(p[1], obj)); break;
					case "FMTW": outLine = Esc(Language.GetText(p[1]).FormatWith(obj)); break;
					case "TRYW":
					{
						string s;
						bool ok = Language.GetText(p[1]).TryFormatWith(obj, out s);
						outLine = (ok ? "1" : "0") + "\t" + Esc(s);
						break;
					}
					case "COND": outLine = Language.GetText(p[1]).ConditionsMetWith(obj) ? "1" : "0"; break;
					case "LOOK":
					case "TRYL":
					case "CONDL":
					{
						var named = ParseNamed(p, 2);
						Func<string, object> lookup = n => { object v; return named.TryGetValue(n, out v) ? v : null; };
						var t = Language.GetText(p[1]);
						if (op == "LOOK") outLine = Esc(t.FormatWith(lookup));
						else if (op == "TRYL") { string s; bool ok = t.TryFormatWith(lookup, out s); outLine = (ok ? "1" : "0") + "\t" + Esc(s); }
						else outLine = t.ConditionsMetWith(lookup) ? "1" : "0";
						break;
					}
					case "EXISTS": outLine = Language.Exists(p[1]) ? "1" : "0"; break;
					case "VAL": outLine = Esc(Language.GetText(p[1]).Value) + "\t" + Esc(Language.GetText(p[1]).UnformattedValue); break;
					case "VAR":
					{
						string v;
						bool ok = Language.TryGetVariation(p[1], p[2], out v);
						outLine = (ok ? "1" : "0") + "\t" + Esc(v);
						break;
					}
					case "CAT": outLine = Language.GetCategorySize(p[1]).ToString(CultureInfo.InvariantCulture); break;
					case "RAND":
					{
						Terraria.Main.rand = new UnifiedRandom(int.Parse(p[2], CultureInfo.InvariantCulture));
						LocalizedText t = Language.RandomFromCategory(p[1]);
						outLine = Esc(t.Key) + "\t" + Esc(t.Value);
						break;
					}
					case "PICK":
					{
						Terraria.Main.rand = new UnifiedRandom(int.Parse(p[2], CultureInfo.InvariantCulture));
						string prefix = p[1];
						LocalizedText t = Language.SelectRandom((string key, LocalizedText text) => key.StartsWith(prefix, StringComparison.Ordinal));
						outLine = Esc(t.Key) + "\t" + Esc(t.Value);
						break;
					}
					case "IDX": outLine = Esc(Lang.GetItemName(int.Parse(p[1], CultureInfo.InvariantCulture)).Key); break;
					case "FINDP":
					{
						string prefix = p[1];
						var found = Language.FindAll((string key, LocalizedText text) => key.StartsWith(prefix, StringComparison.Ordinal));
						outLine = found.Length + "\t" + string.Join("|", found.Select(f => Esc(f.Key)));
						break;
					}
					case "FINDR":
					{
						var found = Language.FindAll(new Regex(p[1]));
						outLine = found.Length + "\t" + string.Join("|", found.Select(f => Esc(f.Key)));
						break;
					}
					case "NT_LIT":
						outLine = Esc(NetworkText.FromLiteral(p[1]).ToString()) + "\t" + Hex(NetworkText.FromLiteral(p[1]));
						break;
					case "NT_KEY":
					{
						var args = p.Skip(2).Select(ParseArg).ToArray();
						NetworkText nt = NetworkText.FromKey(p[1], args);
						outLine = Esc(nt.ToString()) + "\t" + Hex(NetworkText.FromKey(p[1], args));
						break;
					}
					case "NT_FMT":
					{
						var args = p.Skip(2).Select(ParseArg).ToArray();
						NetworkText nt = NetworkText.FromFormattable(p[1], args);
						outLine = Esc(nt.ToString()) + "\t" + Hex(NetworkText.FromFormattable(p[1], args));
						break;
					}
					case "NT_DESER":
					{
						NetworkText nt = NetworkText.FromKey(p[1], p.Skip(2).Select(ParseArg).ToArray());
						byte[] b = StringToBytes(Hex(nt));
						using var ms = new MemoryStream(b);
						using var r = new BinaryReader(ms, Encoding.UTF8, true);
						NetworkText back = NetworkText.Deserialize(r);
						outLine = Esc(back.ToString()) + "\t" + Hex(back);
						break;
					}
					case "NT_DESERL":
					{
						NetworkText nt = NetworkText.FromKey(p[1], p.Skip(2).Select(ParseArg).ToArray());
						byte[] b = StringToBytes(Hex(nt));
						using var ms = new MemoryStream(b);
						using var r = new BinaryReader(ms, Encoding.UTF8, true);
						NetworkText back = NetworkText.DeserializeLiteral(r);
						outLine = Esc(back.ToString()) + "\t" + Hex(back);
						break;
					}
					case "ITEMNAME": outLine = Tx(Lang.GetItemName(int.Parse(p[1], CultureInfo.InvariantCulture))); break;
					case "AFFIX": outLine = Esc(Lang.GetPrefixedItemName(int.Parse(p[1], CultureInfo.InvariantCulture), int.Parse(p[2], CultureInfo.InvariantCulture))); break;
					case "DUMP_ITEMCHUNK": outLine = "skip"; break;
					default: outLine = "unknown-op " + op; break;
				}
			}
			catch (Exception ex)
			{
				outLine = "exception " + ex.GetType().Name;
			}
			lines.Add(op + "\t" + Esc(raw) + "\t" + outLine);
		}
		Write(outPath, lines);
	}

	private static byte[] StringToBytes(string hex)
	{
		var b = new byte[hex.Length / 2];
		for (int i = 0; i < b.Length; i++) b[i] = Convert.ToByte(hex.Substring(i * 2, 2), 16);
		return b;
	}
}
