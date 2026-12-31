// What the port calls for the classes of which a mod has one: itself, its systems, its commands, and what stands over all tiles, items, NPCs and projectiles.
// Several of them share a function of the port, so their lines are gathered first.
using System; using System.Collections.Generic; using System.Linq; using System.Text; using System.Text.RegularExpressions;
using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.Operations;

partial class Translation
{
	static readonly string[] Stages = { "_begin", "_load(", "_on_mod_load(", "static_", "_set_static_defaults", "_post_setup_content", "_post_add_recipes" };
	static readonly HashSet<string> Things5 = new() { "ModItem", "ModProjectile", "ModNPC", "ModBuff", "ModPlayer", "ModBiome", "ModMount", "ModPrefix" };
	/// Lines of `player_start`, `player_enter`, and what is done once, before anything else.
	readonly List<string> starts = new(), enters = new(), awakes = new();
	readonly List<string> world = new(), everywhere = new(), draws = new(), loads = new();
	delegate string Hooking(INamedTypeSymbol t, string name, Func<IMethodSymbol, bool> which = null);
	static readonly string[] Awake = { "Register", "Load", "OnModLoad", "ResizeArrays", "SetStaticDefaults", "PostSetupContent", "PostAddRecipes" }, Silent = { "Unload", "OnModUnload", "PreSaveAndQuit", "OnWorldUnload", "AddRecipes" };
	static readonly string[] WorldTicks = { "PreUpdateWorld", "PostUpdateWorld", "PreUpdateInvasions", "PostUpdateInvasions" };
	static readonly string[] AllTicks = { "PreUpdateEntities", "PreUpdatePlayers", "PostUpdatePlayers", "PreUpdateNPCs", "PostUpdateNPCs", "PreUpdateProjectiles", "PostUpdateProjectiles", "PreUpdateItems", "PostUpdateItems", "PreUpdateTime", "PostUpdateTime", "PostUpdateEverything" };

	void More(Hooking hook, Action<string, string> put, List<string> reset, List<string> ticks, HashSet<string> used, ref bool counts, StringBuilder output)
	{
		// A function of the port: its lines, and what stands before and behind them.
		var parts = new Dictionary<string, (string Before, StringBuilder Lines, string After)>(); void Part(string sign, string line, string before = "", string after = "") { if (after == "" && sign.EndsWith("-> i32") && (sign.Contains("can_hit") || sign.Contains("may_strike"))) after = "1"; if (!parts.ContainsKey(sign)) parts[sign] = (before, new(), after); parts[sign].Lines.Append(line).Append('\n'); }
		bool counted = false; foreach (var (sign, line) in onHits) Part(sign, line);
		foreach (var t in things.Where(t => !Things5.Contains(Kind(t)) && Kind(t) != "ModConfig"))
		{
			string k = Kind(t); string H(string name, Func<IMethodSymbol, bool> which = null) => hook(t, name, which); foreach (string a in Awake) if ((a != "SetStaticDefaults" || k is not ("ModTile" or "ModWall")) && H(a) is { } w)
				// Of a class with one for each NPC or projectile there is none yet: only what does not ask for its own.
				if (Own(t, a) is var am && Me(am) == "Sole") awakes.Add($"{w}({OneOf(t, null)});"); else if (Me(am) is not { } one) awakes.Add(w + "();"); else if (Body(am).Descendants().Any(o => o is IInstanceReferenceOperation)) Report.Miss(t.Name + "." + a, "it asks for its own NPC or projectile before there is one"); else awakes.Add($"{w}({one}(0));");
			 foreach (string s in Silent) used.Add(t.Name + "." + s);
			// Only those a global class is for.
			string For(string what, string line) => H("AppliesToEntity") is { } f ? $"if {f}({(PerEntity(t) ? what + ", " : "")}{what}, true) {{ {line} }}" : line;
			switch (k)
			{
				case "Mod": if (H("HandlePacket") is { } packet) Part("player_message(from: i32, _length: i32)", $"{packet}(Reader::heard(), if from < 0 {{ 255 }} else {{ from }});"); break;
				case "ModSystem":
					foreach (string h in WorldTicks) if (H(h) is { } w) world.Add(w + "();"); foreach (string h in AllTicks) if (H(h) is { } w) everywhere.Add(w + "();"); foreach (string h in new[] { "ClearWorld", "OnWorldLoad", "PostWorldLoad" }) if (H(h) is { } w) loads.Add(w + "();");
					if (Own(t, "ModifyInterfaceLayers") is { IsOverride: true } layers) Layers(t, layers, used);
					if (H("ResetNearbyTileEffects") is { } none) around[0].Add(none + "();"); if (H("TileCountsAvailable") is { } counted1) around[1].Add($"{counted1}(List::of((0..4096).map(tiles_around).collect()));");
					foreach (string h in new[] { "UpdateUI", "PostUpdateInput" }) if (H(h) is { } w) draws.Add(w + (h == "UpdateUI" ? "(The);" : "();")); if (H("PostDrawTiles") is { } over) draws.Add($"in_place(place::WORLD, || {{ {over}(); }});"); if (H("PostWorldGen") is { } gen) madeLast.Add(gen + "();");
					foreach (string h in new[] { "ModifyWorldGenTasks", "ModifyHardmodeTasks" }) if (Own(t, h) is { IsOverride: true } tasks) Passes(t, tasks, h == "ModifyWorldGenTasks" ? making.Add : hard.Add, used); break;
				case "ModCommand":
					if (H("Action") is { } act)
					{
						var name = Own(t, "get_Command") is { } g ? (Body(g) as IBlockOperation)?.Descendants().OfType<IReturnOperation>().FirstOrDefault()?.ReturnedValue?.ConstantValue.Value as string : null;
						if (name == null || !Regex.IsMatch(name, "^[a-z0-9_]+$", RegexOptions.IgnoreCase)) Report.Miss(t.Name, "a command with this name cannot be written"); else Part($"command_{name}(p: i32)", $"let said = Reader::heard_text(); let args = List::of(said.or_empty().split_whitespace().map(Str::of).collect()); {act}(Player(p), cat(&[&Str::of(\"/{name} \"), &said]), args);");
					}
					break;
				case "ModTile":
				{
					string n = "tile_" + Names[t]; if (Gone.Contains("tile:" + Names[t])) break;
					string woken = ""; if (WithThing(t, out int thing))
					{
						var needs1 = now = new Made(); try { string wake = Waking(null); if (!Good(needs1)) throw new Unknown(null, "it needs something that could not be translated"); foreach (string f1 in new[] { $"{n}_placed(x: i32, y: i32, _kind: i32, _style: i32, _way: i32, _other: i32)", $"{n}_near(x: i32, y: i32, seen: i32)" }) Part(f1, $"{wake}({thing}, x, y);"); woken = $"{wake}({thing}, x, y);\n"; }
						catch (Unknown e) { Report.Miss(t.Name, "what stands at it: " + e.Message); } finally { now = null; }
					}
					if (H("RightClick") is { } rc) Part($"{n}_use(_p: i32, x: i32, y: i32) -> i32", "", $"{woken}{rc}(x, y) as i32", " "); if (H("KillMultiTile") is { } km) Part($"{n}_break(x: i32, y: i32)", $"{km}(x, y, 0, 0);");
					if (H("KillTile") is { } kt) Part($"{n}_struck(x: i32, y: i32, how_: i32) -> i32", $"{kt}(x, y, &mut fail, &mut effect, &mut none);", "let (mut fail, mut effect, mut none) = (how_ & 1 != 0, how_ & 2 != 0, how_ & 4 != 0);\n", "how(fail, effect, none)");
					if (H("HitWire") is { } hw) Part($"{n}_wire(x: i32, y: i32)", $"{hw}(x, y);"); if (H("CanExplode") is { } ce) Part($"{n}_explodes(x: i32, y: i32) -> i32", "", $"{ce}(x, y) as i32", " "); if (H("RandomUpdate") is { } ru) Part($"{n}_tick(x: i32, y: i32)", $"{ru}(x, y);"); if (H("NearbyEffects", q => q.Parameters.Length == 3) is { } ne) Part($"{n}_near(x: i32, y: i32, seen: i32)", $"{ne}(x, y, seen != 0);"); break;
				}
				case "GlobalTile":
				{
					if (H("KillTile") is { } kt) Part("tile_all_struck(x: i32, y: i32, how_: i32) -> i32", $"{kt}(x, y, Tile::at(x, y).whole(tile::KIND), &mut fail, &mut effect, &mut none);", "let (mut fail, mut effect, mut none) = (how_ & 1 != 0, how_ & 2 != 0, how_ & 4 != 0);\n", "how(fail, effect, none)");
					if (H("RandomUpdate") is { } ru) Part("tile_all_tick(x: i32, y: i32)", $"{ru}(x, y, Tile::at(x, y).whole(tile::KIND));"); if (H("RightClick") is { } rc) Part("tile_all_use(_p: i32, x: i32, y: i32) -> i32", $"{rc}(x, y, Tile::at(x, y).whole(tile::KIND));", "", "0");
					if (H("NearbyEffects") is { } ne) { var only = OnlyKinds(Own(t, "NearbyEffects")); foreach (var (name, kind) in only == null ? new[] { ("all", "Tile::at(x, y).whole(tile::KIND)") } : only.Select(n => (TileNames[n], n.ToString())).ToArray()) Part($"tile_{name}_near(x: i32, y: i32, seen: i32)", $"{ne}(x, y, {kind}, seen != 0);"); }
					break;
				}
				case "GlobalItem":
				{
					const string held = "Player(p).held()";
					if (H("CanUseItem") is { } can) Part("item_all_can_use(p: i32) -> i32", For(held, $"if !{can}({held}, Player(p)) {{ return 0; }}"), "", "1"); if (H("UseItem") is { } use) Part("item_all_use(p: i32)", For(held, $"used(Player(p), {use}({held}, Player(p)));")); if (H("HoldItem") is { } hold) Part("item_all_hold(p: i32)", For(held, $"{hold}({held}, Player(p));"));
					if (H("Shoot") is { } shoot) Part("item_all_shoot(p: i32, x: f32, y: f32, sx: f32, sy: f32, kind: i32, damage: i32, knock_back: f32) -> i32", For(held, $"if !{shoot}({held}, Player(p), V2(x, y), V2(sx, sy), kind, damage, knock_back) {{ go = 0; }}"), "let mut go = 1;\n", "go");
					if (H("OnHitNPC") is { } hit) Part("item_all_hit_npc(p: i32, n: i32, damage: i32, knock_back: f32, crit: i32)", For(held, $"{hit}({held}, Player(p), Npc(n), Hit {{ damage, knock_back, crit: crit != 0, direction: Player(p).whole(player::DIRECTION), pvp: false, ..Default::default() }}, damage);"));
					if (H("Update") is { } up) { Part("item_all_tick(i: i32)", For("Item(i)", $"{up}(Item(i), &mut 0.1, &mut 7.0);")); Report.Note(t.Name + ".Update", "how fast an item falls stays vanilla's"); }
					foreach (var (h, from, to, more) in new[] { ("UpdateInventory", 0, 58, ""), ("UpdateEquip", 60, 69, ""), ("UpdateAccessory", 63, 69, ", false") }) if (H(h) is { } each) ticks.Add($"(|p: Player| for i in {from}..={to} {{ let i = Item::of(p, i); if !is_air(i) {{ {For("i", $"{each}(i, p{more});")} }} }})");
					break;
				}
				// Asked for each buff there is, once a tick; the place in the list is kept by the one it ends.
				case "GlobalBuff":
				{
					string on(string what, string list) => $"for b in 0..{(list == "npc" ? 20 : 44)} {{ let kind = {what}(p).in_list({list}_list::BUFF_TYPE, b) as i32; if kind > 0 && {what}(p).in_list({list}_list::BUFF_TIME, b) >= 1.0 {{ let mut b = b; CALL }} }}";
					if (hook(t, "Update", m => m.Parameters.Length == 3 && m.Parameters[1].Type.Name == "Player") is { } wears) ticks.Insert(0, $"(|p: Player| {{ let p = p.0; {on("Player", "player").Replace("CALL", $"{wears}(kind, Player(p), &mut b);")} }})");
					if (hook(t, "Update", m => m.Parameters.Length == 3 && m.Parameters[1].Type.Name == "NPC") is { } bears) Part("npc_all_post_ai(p: i32)", on("Npc", "npc").Replace("CALL", $"{bears}(kind, Npc(p), &mut b);"));
					break;
				}
				case "GlobalNPC" or "GlobalProjectile":
				{
					bool shot = k == "GlobalProjectile"; string w = shot ? "Projectile" : "Npc", h = shot ? "projectile_all_" : "npc_all_", it = w + "(p)", me = PerEntity(t) ? it + ", " : "", C1 = Snake(t.Name).ToUpperInvariant();
					string pre = H("PreAI"), ai = H("AI"), post = H("PostAI"), kill = H("OnKill"), hitPlayer = H("OnHitPlayer"), hitNpc = shot ? H("OnHitNPC") : null, effect = shot ? null : H("HitEffect"), rate = shot ? null : H("EditSpawnRate"), collide = shot ? H("OnTileCollide") : null;
					bool kept = PerEntity(t) && Keeps(t); string first = "", gone = "";
					if (kept) { counted = true; statics["SEEN_" + C1] = $"static SEEN_{C1}: Seen<{(shot ? 1001 : 201)}> = Seen::new();"; first = $"if SEEN_{C1}.is_new(p) {{ {Firsts(t)}}}\n"; gone = $"SEEN_{C1}.gone(p);\n"; }
					// Its numbers are set and it is new: its own variables begin, then what it says then. A creature is told while the game makes it, a projectile at its first tick.
					string sets1 = H("SetDefaults"), comes = H("OnSpawn"); if (sets1 != null || comes != null)
					{
						if (first == "") { counted = true; statics["SEEN_" + C1] = $"static SEEN_{C1}: Seen<{(shot ? 1001 : 201)}> = Seen::new();"; first = $"if SEEN_{C1}.is_new(p) {{ }}\n"; gone = $"SEEN_{C1}.gone(p);\n"; }
						if (!shot) starting[t] = first; if (shot) first = first[..^2] + (sets1 == null ? "" : For(it, $"{sets1}({me}{it});")) + (comes == null ? "" : For(it, $"{comes}({me}{it});")) + "}\n";
						else { if (sets1 != null) Part("npc_all_born(p: i32)", gone + first + For(it, $"{sets1}({me}{it});")); if (comes != null) { statics["CAME_" + C1] = $"static CAME_{C1}: Seen<201> = Seen::new();"; first += $"if CAME_{C1}.is_new(p) {{ {For(it, $"{comes}({me}{it});")} }}\n"; gone += $"CAME_{C1}.gone(p);\n"; } }
					}
					if (PerEntity(t)) starting.TryAdd(t, first); if (pre != null || first != "") Part(h + "pre_ai(p: i32) -> i32", first + (pre == null ? "" : For(it, $"if !{pre}({me}{it}) {{ go = 0; }}")), "let mut go = 1;\n", "go"); foreach (string x in new[] { ai, post }) if (x != null) Part(h + "post_ai(p: i32)", For(it, $"{x}({me}{it});"));
					if (kill != null || gone != "") Part(h + "kill(p: i32) -> i32", (kill == null ? "" : For(it, $"{kill}({me}{it}{(shot ? ", Projectile(p).whole(projectile::TIME_LEFT)" : "")});")) + gone, "", "1"); if (effect != null) Part("npc_all_hit(p: i32, direction: i32, damage: i32)", For(it, $"{effect}({me}{it}, Hit {{ damage, direction, ..Default::default() }});"));
					if (hitPlayer != null) Part(h + "hit_player(p: i32, who: i32)", For(it, $"{hitPlayer}({me}{it}, Player(who), Hit {{ damage: {it}.whole({(shot ? "projectile" : "npc")}::DAMAGE), ..Default::default() }});")); if (hitNpc != null) Part(h + "hit_npc(p: i32, n: i32, damage: i32, knock_back: f32, crit: i32)", For(it, $"{hitNpc}({me}{it}, Npc(n), Hit {{ damage, knock_back, crit: crit != 0, direction: {it}.whole(projectile::DIRECTION), pvp: false, ..Default::default() }}, damage);"));
					if (collide != null) Part(h + "collide(p: i32, x: f32, y: f32) -> i32", For(it, $"if !{collide}({me}{it}, V2(x, y)) {{ go = 0; }}"), "let mut go = 1;\n", "go");
					if (!shot && H("UpdateLifeRegen") is { } regen) Part("npc_all_regen(p: i32, damage: i32) -> i32", For(it, $"{regen}({me}{it}, &mut damage);"), "let mut damage = damage;\n", "damage");
					// The port asks how many times as often, tModLoader hands over vanilla's 600 and 5.
					if (rate != null) { Report.Note(Where(Own(t, "EditSpawnRate")), "it is asked with the numbers of a day at the surface; what it makes of them counts everywhere"); foreach (var (f, back) in new[] { ("rate", "600.0 / rate.max(1) as f32"), ("most", "most.max(0) as f32 / 5.0") }) Part($"player_spawn_{f}(p: i32) -> f32", $"{rate}({(me == "" ? "" : w + "(-1), ")}Player(p), &mut rate, &mut most);", "let (mut rate, mut most) = (600, 5);\n", back); }
					break;
				}
			}
			foreach (var m in t.GetMembers().OfType<IMethodSymbol>().Where(m => m.IsOverride && m.MethodKind == MethodKind.Ordinary && !used.Contains(t.Name + "." + m.Name) && !inFile.Contains(m) && m.Name is not ("SetStaticDefaults" or "SetupStatic" or "SafeSetStaticDefaults" or "SafeSetDefaults" or "GetHashCode" or "Equals" or "ToString"))) unplaced.Add(m);
		}
		counts |= counted; foreach (var (sign, p) in parts) put(sign, p.Before + p.Lines + p.After);
	}
	Dictionary<long, string> tileNames; Dictionary<long, string> TileNames => tileNames ??= (C.GetTypeByMetadataName("Terraria.ID.TileID")?.GetMembers().OfType<IFieldSymbol>() ?? Array.Empty<IFieldSymbol>()).Where(f => f.HasConstantValue && f.Name != "Count").GroupBy(f => Convert.ToInt64(f.ConstantValue)).ToDictionary(g => g.Key, g => g.First().Name);
	/// The kinds a method over all tiles is only for: each of its statements begins with `if (type == N`. Null: any.
	List<long> OnlyKinds(IMethodSymbol m)
	{
		if (Body(m) is not IBlockOperation b) return null; var all = new List<long>();
		foreach (var s in b.Operations)
		{
			if (s is IReturnOperation { ReturnedValue: null } || s is IVariableDeclarationGroupOperation && !s.Descendants().Any(d => d is IInvocationOperation or IObjectCreationOperation)) continue; if (s is not IConditionalOperation { WhenFalse: null } c) return null; var q = Bare(c.Condition); while (q is IBinaryOperation { OperatorKind: BinaryOperatorKind.ConditionalAnd } and) q = Bare(and.LeftOperand);
			if (q is not IBinaryOperation { OperatorKind: BinaryOperatorKind.Equals } e || Bare(e.LeftOperand) is not IParameterReferenceOperation { Parameter.Name: "type" } || Value(e.RightOperand) is not { } n || !TileNames.ContainsKey(Convert.ToInt64(n))) return null; all.Add(Convert.ToInt64(n));
		}
		return all.Count > 0 ? all.Distinct().ToList() : null;
	}
	/// Steps of a mod in the making of a world: those it puts between vanilla's come after them here.
	readonly List<string> hard = new(), making = new(), madeLast = new();
	void Passes(INamedTypeSymbol t, IMethodSymbol m, Action<string> put, HashSet<string> used)
	{
		used.Add(t.Name + "." + m.Name); int n = 0;
		foreach (var o in Body(m).Descendants().OfType<IObjectCreationOperation>().Where(o => Derived(o.Type, "GenPass")))
			try
			{
				// One that takes the place of vanilla's is left to vanilla: the world is already made.
				if (o.Parent is ISimpleAssignmentOperation { Target: IPropertyReferenceOperation { Property.IsIndexer: true } }) { Report.Note(Where(m), "vanilla's own step stays: " + Short(o.Syntax)); continue; }
				IMethodSymbol apply = IsOwn(o.Type) ? Own((INamedTypeSymbol)o.Type, "ApplyPass") : null; var needs = now = new Made(); inside = m; string line;
				try { line = apply == null ? DoneNow(o.Arguments.OrderBy(x => x.Parameter.Ordinal).ElementAt(1).Value, o) : $"{{ let step = {Created(o)}; {Own(apply, null, new[] { "The", "The" }, o).Replace("(me, ", "(step, ")}; }}"; } finally { now = null; } if (!needs.Needs.All(Good)) throw new Unknown(o, "it needs something that could not be translated"); put($"(|| {{ {line} }})();"); n++; Report.Did("methods with code");
			}
			catch (Unknown e) { Report.Miss(Where(m), e.Message); }
		if (n > 0) Report.Note(Where(m), "its steps come after all of vanilla's"); else if (!Body(m).Descendants().Any(o => o is IObjectCreationOperation)) Report.Miss(Where(m), "vanilla's own steps cannot be changed");
	}
	static bool Derived(ITypeSymbol t, string from) { for (; t != null; t = t.BaseType) if (t.Name == from) return true; return false; }
	string Begin(string field, string slot) => stores.Contains(field) ? $"{field}.with(|s_| s_.begin({slot})); " : $"{field}.begin({slot}); ";

	/// What came together from all classes: the ticks, coming into a world, and the first call of all.
	void Last(Action<string, string> put, bool counts, bool tick)
	{
		// What the code has changed in a setting that is a list is saved at the next tick.
		if (made.Values.Any(d => Good(d) && d.Text?.Contains("listed(\"") == true)) everywhere.Add("save_lists();");
		if (hard.Count > 0) { statics["HARD"] = "static HARD: Kept<1> = Kept::new();"; world.Add($"let hard = if of_world(world::HARD_MODE) != 0.0 {{ 2 }} else {{ 1 }}; if HARD.get::<i32>(0) == 1 && hard == 2 {{\n{string.Join("\n", hard)}\n}} HARD.set(0, hard);"); } everywhere.AddRange(ticksHere); string all = string.Join("\n", everywhere), first = string.Join("\n", loads); if (loads.Count > 0) statics["LOADED"] = "static LOADED: Kept<1> = Kept::new();";
		if (counts || world.Count + everywhere.Count + loads.Count > 0) put("world_tick()", (counts ? "a_tick();\n" : "") + (loads.Count > 0 ? $"if of_world(world::SIDE) == 2.0 && !LOADED.get::<bool>(0) {{ LOADED.set(0, true);\n{first}\n}}\n" : "") + string.Join("\n", world) + "\n" + all);
		if (starts.Count > 0 || counts || everywhere.Count > 0) put("player_start(p: i32)", (counts || everywhere.Count > 0 ? $"if of_world(world::SIDE) == 1.0 && p == tmod_rt::me() {{ {(counts ? "a_tick();" : "")}\n{all}\n}}\n" : "") + string.Join("\n", starts));
		var kept = fields.Where(f => !f.Key.IsStatic && Kind(f.Key.ContainingType) == "ModPlayer").ToList(); if (kept.Count + enters.Count + loads.Count > 0) put("player_enter(p: i32)", string.Concat(kept.Select(f => Begin(f.Value, "p"))) + "\n" + first + "\n" + string.Join("\n", enters)); if (draws.Count > 0) put("player_draw(_p: i32)", string.Join("\n", draws) + (draws.Any(d => d.StartsWith("in_layer(")) ? "\nafter_layers();" : ""));
		// One step after the other, as tModLoader's stages go. One that stops with a mistake costs only itself: the port calls this again, and it goes on behind it.
		if (making.Count + madeLast.Count > 0) put("world_step(n: i32) -> i32", $"match n {{\n{string.Concat(making.Concat(madeLast).Select((s, i) => $"{i} => {{ {s} }}\n"))}_ => return 0,\n}}\n1");
		if (awakes.Count > 0)
		{
			// As tModLoader: every `Load` before the first `OnModLoad`, whose name has the other's in it.
			static int Stage(string s) => s.Contains("_on_mod_load(") ? 2 : Array.FindIndex(Stages, x => s.Contains(x)) is var n && n < 0 ? 0 : n; var all1 = awakes.OrderBy(Stage).ToList();
			statics["AWAKE"] = $"static AWAKE: Kept<1> = Kept::new();\n#[no_mangle]\npub extern \"C\" fn awake() {{\nlet all: [fn(); {all1.Count}] = [\n{string.Join("\n", all1.Select(a => $"|| {{ {a} }},"))}\n];\nwhile let Some(step) = all.get(AWAKE.get::<i32>(0) as usize) {{ AWAKE.set(0, AWAKE.get::<i32>(0) + 1); step(); }}\n}}";
		}
	}
}
