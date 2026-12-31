// A mod built on a library whose windows the kit has (`kit/Window.cs`): its program goes into the module as it is (`Whole.cs`), and `lib.rs` only calls it.
// Items, recipes, settings, keys and pictures are made as for any other mod.
using System; using System.Collections.Generic; using System.IO; using System.Linq; using System.Reflection.Metadata; using System.Reflection.PortableExecutable; using System.Text; using System.Text.RegularExpressions;
using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.CSharp.Syntax;

sealed partial class Translation
{
	/// The libraries the kit stands for: such a mod is needed to read another, and is not translated itself.
	public static readonly HashSet<string> InKit = new() { "SilkyUIFramework" };
	public static string Kit => Path.Combine(AppContext.BaseDirectory, "kit.dll");
	/// The mod runs as a program of its own (`Whole.cs`).
	public bool RunsWhole;
	/// Its windows, tiles and what stands at them, players, systems and the use of its items run as a program; its creatures, shots and buffs are written as Rust.
	public bool RunsBoth;
	/// The mod has windows of vanilla's parts, and things at tiles that keep something: neither can be told piece by piece. One full of creatures and shots stays in pieces: these share what its players keep.
	public static bool AsBoth(string library) => !AsWhole(library) && Bases(library, "UIState") > 0 && Bases(library, "ModTileEntity") > 0 && Bases(library, "ModNPC", "ModProjectile") < Bases(library, "ModTile");
	static int Bases(string library, params string[] names)
	{
		if (!File.Exists(Kit)) return 0; using var s = File.OpenRead(library); using var p = new PEReader(s); if (!p.HasMetadata) return 0; var md = p.GetMetadataReader();
		return md.TypeDefinitions.Select(h => md.GetTypeDefinition(h)).Count(t => { for (int n = 0; n < 9 && !t.BaseType.IsNil; n++) { if (t.BaseType.Kind == HandleKind.TypeReference) return names.Contains(md.GetString(md.GetTypeReference((TypeReferenceHandle)t.BaseType).Name)); if (t.BaseType.Kind != HandleKind.TypeDefinition) return false; t = md.GetTypeDefinition((TypeDefinitionHandle)t.BaseType); } return false; });
	}
	/// Both in one: the program's functions, and those of the pieces; what both have calls the one and the other.
	public string BothCode(string library, IEnumerable<string> folders)
	{
		string one = WholeCode(library, folders); int methods = Report.Done["methods with code"]; string two = Code() ?? ""; Report.Done["methods with code"] = Report.Done.GetValueOrDefault("methods with code") + 0; _ = methods;
		foreach (Match m in Regex.Matches(one, @"pub extern ""C"" fn (\w+)\((.*?)\)( -> \w+)? \{ (.*) \}\n"))
		{
			string n = m.Groups[1].Value, sign = $"#[no_mangle]\npub extern \"C\" fn {n}("; if (!two.Contains(sign)) continue; two = two.Replace(sign, $"fn pieces_{n}(");
			string with = string.Join(", ", m.Groups[2].Value.Split(',').Where(x => x.Trim() != "").Select(x => x.Split(':')[0].Trim())); one = one.Replace(m.Value, m.Value[..^3] + $"; pieces_{n}({with}); }}\n");
		}
		return one + "\n" + two;
	}
	/// In such a mod: what the pieces have.
	bool InPieces(INamedTypeSymbol t) => !RunsBoth || Kind(t) is "ModNPC" or "ModProjectile" or "ModBuff" or "ModBiome" or "ModMount" or "ModPrefix" or "ModSystem";
	public static bool AsWhole(string library)
	{
		if (!File.Exists(Kit) || InKit.Contains(Path.GetFileNameWithoutExtension(library))) return false; using var s = File.OpenRead(library); using var p = new PEReader(s); if (!p.HasMetadata) return false; var md = p.GetMetadataReader(); if (md.AssemblyReferences.Any(r => InKit.Contains(md.GetString(md.GetAssemblyReference(r).Name)))) return true;
		// Windows made of vanilla's own parts, and nothing that lives in the world: such a mod is a tool, and what it does lies in its windows.
		bool On(TypeDefinition t, params string[] names) { for (int n = 0; n < 9; n++) { string own = null; if (t.BaseType.IsNil) return false; if (t.BaseType.Kind == HandleKind.TypeReference) own = md.GetString(md.GetTypeReference((TypeReferenceHandle)t.BaseType).Name); else if (t.BaseType.Kind != HandleKind.TypeDefinition) return false; if (own != null) return names.Contains(own); t = md.GetTypeDefinition((TypeDefinitionHandle)t.BaseType); } return false; }
		// Or of the mod's own: it puts itself among the layers of the window, and has a class that draws with a few built on it.
		string Named(TypeDefinition t) => md.GetString(t.Name); bool Way(TypeDefinition t, string name, bool fresh) => t.GetMethods().Select(m => md.GetMethodDefinition(m)).Any(m => md.GetString(m.Name) == name && (m.Attributes & System.Reflection.MethodAttributes.Virtual) != 0 && (!fresh || (m.Attributes & System.Reflection.MethodAttributes.NewSlot) != 0));
		bool Own(List<TypeDefinition> all) => all.Any(t => Way(t, "ModifyInterfaceLayers", false)) && all.Any(b => !b.BaseType.IsNil && b.BaseType.Kind == HandleKind.TypeReference && md.GetString(md.GetTypeReference((TypeReferenceHandle)b.BaseType).Name) == "Object" && Way(b, "Draw", true) && Way(b, "Update", true) && all.Count(t => !t.BaseType.IsNil && t.BaseType.Kind == HandleKind.TypeDefinition && Named(md.GetTypeDefinition((TypeDefinitionHandle)t.BaseType)) == Named(b)) >= 3);
		var all = md.TypeDefinitions.Select(h => md.GetTypeDefinition(h)).ToList(); return (all.Any(t => On(t, "UIState")) || Own(all)) && !all.Any(t => On(t, "ModItem", "ModNPC", "ModProjectile", "ModTile", "ModTileEntity", "ModBuff", "ModPrefix", "ModWall"));
	}
	bool every; byte[] program; readonly Dictionary<string, string> ofLibraries = new();
	/// `lib.rs` of such a mod.
	public string WholeCode(string library, IEnumerable<string> folders)
	{
		Program.Part(0.65, "making its program ready"); var w = new Whole(library, Kit, folders);
		var set = settings.Select(s => (s.Key, Regex.Match(s.Value, "set_to\\(\"(.*?)\"\\)"))).Where(s => s.Item2.Success).Select(s => (s.Key.ContainingType.ToDisplayString(), s.Key.Name, s.Item2.Groups[1].Value, TypeOf(s.Key).SpecialType switch { SpecialType.System_Boolean => 2, SpecialType.System_Single => 0, SpecialType.System_Double => 3, _ => 1 })).ToList();
		var byName = Names.GroupBy(n => n.Key.Name).ToDictionary(g => g.Key, g => g.First().Value); program = w.Build(n => byName.GetValueOrDefault(n) ?? Snake(n), set); Report.Done["methods with code"] = w.Methods;
		foreach (var m in w.Missing.Where(m => !m.Key.StartsWith("System.Array::System.Collections.IList.") && !m.Key.StartsWith("System.ThrowHelper") && !m.Key.StartsWith("System.Collections.Generic.KeyValuePair::PairToString") && !m.Key.EndsWith("::System.Collections.IEnumerable.GetEnumerator"))) Report.Miss(m.Key, "the port has nothing for it; asked by " + string.Join(", ", m.Value.Take(4)) + (m.Value.Count > 4 ? " and others" : ""));
		foreach (string n in w.Never.Where(n => !n.EndsWith(".AddRecipes"))) Report.Note(n, "the port does not call it yet");
		// Code of a library runs in this program: it finds its pictures and texts here too.
		foreach (var n in Others.Values.Where(n => n.File != null && n.Libraries.Count > 0)) { var m = TmodFile.Read(n.File, k => k == "Info" || k.EndsWith(".hjson") || (k.EndsWith(".rawimg") || k.EndsWith(".png")) && !k.StartsWith("icon")); foreach (var t in Media.Texts(m)) ofLibraries.TryAdd(t.Key, t.Value); var seen = m.Files.Keys.Where(k => k.EndsWith(".rawimg") || k.EndsWith(".png")).ToList(); if (seen.Count <= 200) foreach (string k in seen) { var b0 = m.Files[k]; Mod.Files.Add(n.Name + "/" + k, b0, b0.Length); } }
		var pictures = new List<string>(); foreach (string f in Mod.Files.Keys.Where(k => k.EndsWith(".rawimg") || k.EndsWith(".png")).OrderBy(k => k, StringComparer.Ordinal)) { string own = f[..f.LastIndexOf('.')]; if (own.StartsWith("icon")) continue; try { pictures.Add($"({Table.Text(own)}, {Regex.Match(PictureOf(Mod.Name + "/" + own, null), "\".*?\"").Value})"); } catch (Unknown) { } }
		// What has no page of ours the program keeps itself, with the character (`KeepSettings`).
		Report.Notes.RemoveAll(n => n.What.Contains("cannot be set in the menu"));
		// Files whose way stands in the code.
		var said = C.SyntaxTrees.SelectMany(t => t.GetRoot().DescendantTokens()).Where(t => t.Value is string).Select(t => (string)t.Value).ToHashSet(); string into = Path.Combine(to, "code", "src"); File.WriteAllBytes(Path.Combine(into, "program.bin"), program); File.WriteAllText(Path.Combine(into, "real.rs"), w.Real());
		var given = new List<string>(); foreach (string f in Mod.Files.Keys.Where(k => !k.StartsWith(".") && !k.StartsWith("description") && (Path.GetExtension(k) is ".yaml" or ".yml" or ".json" or ".txt" or ".xml" or ".csv") && (said.Contains(k) || said.Contains(Mod.Name + "/" + k))).OrderBy(k => k, StringComparer.Ordinal)) { string name = $"file_{given.Count}.bin"; File.WriteAllBytes(Path.Combine(into, name), Mod.Files[f]); given.Add($"({Table.Text(f)}, include_bytes!(\"{name}\"))"); }
		every = true; statics.Remove("TEXTS"); Texts(); var b = new StringBuilder(RunsBoth ? "" : statics["TEXTS"] + "\n"); void Out(string sign, string body) => b.Append($"#[no_mangle]\npub extern \"C\" fn {sign} {{ {body} }}\n");
		b.Append($"mod real;\nuse tmod_rt::whole_game::{{self, enter}};\nstatic ABOUT: whole_game::About = whole_game::About {{ name: {Table.Text(Mod.Name)}, version: {Table.Text(Mod.Version)}, title: {Table.Text(Mod.Info.GetValueOrDefault("displayName") ?? Mod.Name)},\npictures: &[{string.Join(", ", pictures)}],\nfiles: &[{string.Join(", ", given)}],\ntexts: TEXTS }};\n");
		Out("awake()", "whole_game::start(include_bytes!(\"program.bin\"), &ABOUT, real::ALL);"); Out("player_start(p: i32)", "whole_game::player_start(p);"); Out("player_enter(p: i32)", "whole_game::player_enter(p);"); foreach (var (a, h) in new[] { ("save", "Save"), ("draw", "Draw") }) Out($"player_{a}(p: i32)", $"enter(\"{h}\", &[p]);");
		if (w.Kinds.Contains("GlobalNPC")) Out("npc_all_kill(n: i32) -> i32", RunsBoth ? "enter(\"Fell\", &[n])" : "enter(\"Killed\", &[n])"); if (w.Does.Contains("GlobalNPC.PreAI")) Out("npc_all_pre_ai(n: i32) -> i32", "enter(\"PreAI\", &[n])");
		if (w.Does.Contains("GlobalNPC.EditSpawnRate")) foreach (var (a, h) in new[] { ("rate", "Rate"), ("most", "Most") }) Out($"player_spawn_{a}(p: i32) -> f32", $"f32::from_bits(enter(\"{h}\", &[p]) as u32)");
		if (w.Does.Contains("ModPlayer.UpdateEquips") || w.Does.Contains("ModPlayer.PostUpdateEquips")) Out("player_tick(p: i32)", "enter(\"Equips\", &[p]);");
		if (w.Does.Contains("ModPlayer.ImmuneTo")) Out("player_hurts(p: i32, _npc: i32, _projectile: i32, damage: i32, _direction: i32, cooldown: i32, dodgeable: i32) -> i32", "if enter(\"Immune\", &[p, cooldown, dodgeable]) != 0 { i32::MIN } else { damage }");
		string Numbered(string kind, string n) => $"{{ static N: Number = Number::new(names::{kind}, \"{n}\"); N.get() }}"; var carried = new List<string>();
		if (RunsBoth)
		{
			Out("world_save()", "enter(\"WorldSave\", &[]);"); Out("player_shift_click(p: i32, context: i32, slot: i32) -> i32", "enter(\"Shift\", &[p, context, slot])");
			foreach (var t in things.Where(t => Kind(t) == "ModTile" && !Gone.Contains("tile:" + Names[t])))
			{
				string n = Names[t]; bool Does(string x) => Own(t, x) != null; if (Does("RightClick")) Out($"tile_{n}_use(p: i32, x: i32, y: i32) -> i32", "enter(\"TileUse\", &[p, x, y])"); if (Does("KillTile")) Out($"tile_{n}_struck(x: i32, y: i32, how: i32) -> i32", "enter(\"TileHit\", &[x, y, how])");
				if (Does("KillMultiTile")) Out($"tile_{n}_break(x: i32, y: i32)", $"enter(\"TileBreak\", &[{Numbered("TILE", n)}, x, y]);"); if (Does("CanExplode")) Out($"tile_{n}_explodes(x: i32, y: i32) -> i32", "enter(\"TileExplodes\", &[x, y])"); if (Does("TileFrame")) Out($"tile_{n}_laid(x: i32, y: i32) -> i32", "(enter(\"TileLaid\", &[x, y]) == 0) as i32");
				Out($"tile_{n}_may_place(x: i32, y: i32, kind: i32, style: i32, way: i32, other: i32) -> i32", "(enter(\"TileMay\", &[kind, x, y, style, way, other]) >= 0) as i32"); Out($"tile_{n}_placed(x: i32, y: i32, kind: i32, style: i32, way: i32, other: i32)", "enter(\"TilePut\", &[kind, x, y, style, way, other]);");
			}
			foreach (var t in things.Where(t => Kind(t) == "ModItem"))
			{
				string n = Names[t], kind = Numbered("ITEM", n); if (Own(t, "CanUseItem") is { IsOverride: true }) Out($"item_{n}_can_use(p: i32) -> i32", $"enter(\"ItemMay\", &[p, {kind}])"); if (Own(t, "UseItem") is { IsOverride: true }) Out($"item_{n}_use(p: i32)", $"enter(\"ItemUse\", &[p, {kind}]);");
				if (Own(t, "HoldItem") is { IsOverride: true }) Out($"item_{n}_hold(p: i32)", $"enter(\"ItemHeld\", &[p, {kind}]);"); if (Own(t, "UpdateInventory") is { IsOverride: true }) carried.Add($"{{ let kind = {kind}; if (0..=58).any(|i| Item::of(Player(p), i).kind() == kind) {{ enter(\"ItemCarried\", &[p, kind]); }} }}");
			}
			if (carried.Count > 0) Out("player_tick(p: i32)", string.Join(" ", carried));
		}
		foreach (var t in things.Where(t => Kind(t) == "ModItem"))
		{
			string n = Names[t]; if (Own(t, "Update") is { IsOverride: true }) Out($"item_{n}_tick(i: i32)", "enter(\"ItemTick\", &[i]);"); if (Own(t, "GrabRange") is { IsOverride: true }) Out($"item_{n}_range(p: i32, i: i32, range: i32) -> i32", "enter(\"ItemRange\", &[p, i, range])");
			if (Own(t, "GrabStyle") is { IsOverride: true }) Out($"item_{n}_pull(p: i32, i: i32) -> i32", "enter(\"ItemPull\", &[p, i])"); if (Own(t, "OnPickup") is { IsOverride: true }) Out($"item_{n}_pickup(p: i32, i: i32) -> i32", "enter(\"ItemPickup\", &[p, i])");
		}
		Report.Note("the mod", "its windows are drawn by the translator's own writing of Terraria's window parts and of " + string.Join(", ", InKit) + ": they do the same but may look a little different"); return b.ToString();
	}
}
