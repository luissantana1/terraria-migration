// What a mod changes at a blow, on a creature and on a player, from all its classes: the port asks once for each blow, and the lines stand in tModLoader's order.
using System; using System.Collections.Generic; using System.Linq; using System.Text;
using Microsoft.CodeAnalysis;

partial class Translation
{
	/// At a creature: what strikes, the creature, the player. At a player: what strikes, himself, and whether he is hurt at all. Then the rest.
	readonly List<string>[] struck = { new(), new(), new() }, hurts = { new(), new(), new() };
	readonly List<string> immune = new(), free = new(), dodges = new(), hurt = new(), after = new(), dies = new(), died = new(), weapon = new(), crits = new(), most = new();
	readonly List<(string Sign, string Line)> onHits = new();
	const string SHOT_HIT = "projectile_all_hit_npc(p: i32, n: i32, damage: i32, knock_back: f32, crit: i32)", HAND_HIT = "item_all_hit_npc(p: i32, n: i32, damage: i32, knock_back: f32, crit: i32)", SHOT_MAY = "projectile_all_can_hit_npc(p: i32, n: i32) -> i32", SHOT_MAY_HIM = "projectile_all_can_hit_player(p: i32, who: i32) -> i32", HAND_MAY = "item_all_may_strike(p: i32, n: i32) -> i32";
	bool opened;

	void Blows(Hooking hook, List<string> reset)
	{
		foreach (var t in things)
		{
			string k = Kind(t); if (k is not ("ModItem" or "GlobalItem" or "ModProjectile" or "GlobalProjectile" or "ModNPC" or "GlobalNPC" or "ModPlayer")) continue; if (Things5.Contains(k) && Gone.Contains(k[3..].ToLowerInvariant() + ":" + Names[t])) continue;
			string H(string name, Func<IMethodSymbol, bool> which = null) => hook(t, name, which); bool all = k.StartsWith("Global"), each = PerEntity(t); string its = k[(all ? 6 : 3)..];
			// Of a thing: only when it is that one. Over all: only those it is for.
			string If(string what, string line) { if (what is "hand_" or "by_" or "npc_") return $"if {what}.0 >= 0 {{ {If1(what, line)} }}"; return If1(what, line); }
			string If1(string what, string line) { if (all) return hook(t, "AppliesToEntity") is { } f ? $"if {f}({(each ? what + ", " : "")}{what}, true) {{ {line} }}" : line; return k == "ModPlayer" ? line : $"if {what}.kind() == {Number(its == "NPC" ? "NPC" : its.ToUpperInvariant(), Key(t))} {{ {(its == "Item" ? $"with_item({what}); " : "")}{line} }}"; }
			// What it is called with first: itself, and over all what it stands over.
			string On(string what) => k == "ModPlayer" ? "who_" : all ? (each ? what + ", " : "") + what : what; void Add(List<string> to, string what, string f, string rest) { if (f != null) to.Add(If(what, $"{f}({On(what)}{rest});")); }
			void Asks(string sign, string what, string f, string rest, bool maybe) { if (f != null) onHits.Add((sign, If(what, maybe ? $"if !{f}({On(what)}{rest}).unwrap_or(true) {{ return 0; }}" : $"if !{f}({On(what)}{rest}) {{ return 0; }}"))); }
			const string HIT = ", Hit { damage, knock_back, crit: crit != 0, direction: SIDE, ..Default::default() }, damage";
			switch (its)
			{
				case "Item":
				{
					const string hand = "hand_", held = "Player(p).held()"; if (all) Add(struck[0], hand, H("ModifyHitNPC"), ", who_, n_, &mut c"); else if (H("ModifyHitNPC") is { } mh) struck[0].Add(If(hand, $"{mh}(who_, n_, &mut c);")); 
					if (H("ModifyWeaponDamage") is { } wd) weapon.Add(If("i_", all ? $"{wd}({On("i_")}, who_, &mut damage);" : $"{wd}(who_, &mut damage);")); if (H("ModifyWeaponCrit") is { } wc) crits.Add(If("i_", all ? $"{wc}({On("i_")}, who_, &mut crit);" : $"{wc}(who_, &mut crit);"));
					if (H("CanHitNPC") is { } ch) onHits.Add((HAND_MAY, If(held, $"if !{ch}({(all ? On(held) + ", " : "")}Player(p), Npc(n)).unwrap_or(true) {{ return 0; }}"))); break;
				}
				case "Projectile":
					if (all) { Add(struck[0], "by_", H("ModifyHitNPC"), ", n_, &mut c"); Asks(SHOT_MAY, "Projectile(p)", H("CanHitNPC"), ", Npc(n)", true); Asks(SHOT_MAY_HIM, "Projectile(p)", H("CanHitPlayer"), ", Player(who)", false); } Add(hurts[0], "by_", H("ModifyHitPlayer"), ", who_, &mut c"); break;
				case "NPC":
				{
					Add(struck[1], "n_", H("ModifyIncomingHit"), ", &mut c"); if (H("ModifyHitByItem") is { } hi) struck[1].Add(If("n_", $"if by_.0 < 0 && who_.0 >= 0 {{ {hi}({On("n_")}, who_, hand_, &mut c); }}")); if (H("ModifyHitByProjectile") is { } hp) struck[1].Add(If("n_", $"if by_.0 >= 0 {{ {hp}({On("n_")}, by_, &mut c); }}"));
					if (H("ModifyHitPlayer") is { } mp) hurts[0].Add(If("npc_", $"{mp}({On("npc_")}, who_, &mut c);"));
					if (H("OnHitByItem") is { } oi) onHits.Add((HAND_HIT, If("Npc(n)", $"{oi}({On("Npc(n)")}, Player(p), Player(p).held(){HIT});"))); if (H("OnHitByProjectile") is { } op) onHits.Add((SHOT_HIT, If("Npc(n)", $"{op}({On("Npc(n)")}, Projectile(p){HIT});")));
					Asks(SHOT_MAY, "Npc(n)", H("CanBeHitByProjectile"), ", Projectile(p)", true); Asks(HAND_MAY, "Npc(n)", H("CanBeHitByItem"), ", Player(p), Player(p).held()", true); break;
				}
				case "Player":
				{
					if (H("ModifyHitNPC") is { } mn) struck[2].Add($"if who_.0 >= 0 {{ {mn}(who_, n_, &mut c); }}"); if (H("ModifyHitNPCWithItem") is { } wi) struck[2].Add($"if by_.0 < 0 && who_.0 >= 0 {{ {wi}(who_, hand_, n_, &mut c); }}"); if (H("ModifyHitNPCWithProj") is { } wp) struck[2].Add($"if by_.0 >= 0 && who_.0 >= 0 {{ {wp}(who_, by_, n_, &mut c); }}");
					string shooter = "let who_ = Player(Projectile(p).whole(projectile::OWNER)); if who_.0 < 255 "; if (H("OnHitNPCWithItem") is { } oi) onHits.Add((HAND_HIT, $"{oi}(Player(p), Player(p).held(), Npc(n){HIT});")); if (H("OnHitNPCWithProj") is { } op) onHits.Add((SHOT_HIT, $"{{ {shooter}{{ {op}(who_, Projectile(p), Npc(n){HIT}); }} }}"));
					if (H("OnHitNPC") is { } on) { onHits.Add((HAND_HIT, $"{on}(Player(p), Npc(n){HIT});")); onHits.Add((SHOT_HIT, $"{{ {shooter}{{ {on}(who_, Npc(n){HIT}); }} }}")); }
					if (H("CanHitNPCWithProj") is { } cp) onHits.Add((SHOT_MAY, $"if Projectile(p).whole(projectile::OWNER) < 255 && !{cp}(Player(Projectile(p).whole(projectile::OWNER)), Projectile(p), Npc(n)).unwrap_or(true) {{ return 0; }}")); if (H("CanHitNPC") is { } ch) onHits.Add((HAND_MAY, $"if !{ch}(Player(p), Npc(n)) {{ return 0; }}"));
					if (H("ModifyHitByNPC") is { } bn) hurts[1].Add($"if npc_.0 >= 0 {{ {bn}(who_, npc_, &mut c); }}"); if (H("ModifyHitByProjectile") is { } bp) hurts[1].Add($"if by_.0 >= 0 {{ {bp}(who_, by_, &mut c); }}"); if (H("ModifyHurt") is { } mu) hurts[2].Add($"{mu}(who_, &mut c);");
					if (H("ImmuneTo") is { } im) immune.Add($"if {im}(who_, The, cooldown, dodgeable != 0) {{ return i32::MIN; }}"); if (H("FreeDodge") is { } fd) free.Add($"if {fd}(who_, hit) {{ return i32::MIN; }}"); if (H("ConsumableDodge") is { } cd) dodges.Add($"if {cd}(Player(who), hit) {{ return 1; }}");
					if (H("OnHurt") is { } oh) hurt.Add($"{oh}(who_, hit);"); if (H("PostHurt") is { } ph) after.Add($"{ph}(who_, hit);"); if (H("OnHitByNPC") is { } hn) after.Add($"if by.0 >= 0 {{ {hn}(who_, Npc(by.0), hit); }}"); if (H("OnHitByProjectile") is { } hp) after.Add($"if by.1 >= 0 {{ {hp}(who_, Projectile(by.1), hit); }}");
					if (H("PreKill") is { } pk) dies.Add($"if !{pk}(Player(p), 0.0, 0, false, &mut true, &mut true) {{ return 0; }}"); if (H("Kill") is { } ki) died.Add($"{ki}(Player(p), 0.0, 0, false);");
					if (H("ModifyWeaponDamage") is { } wd) weapon.Add($"{wd}(who_, i_, &mut damage);"); if (H("ModifyWeaponCrit") is { } wc) crits.Add($"{wc}(who_, i_, &mut crit);");
					// tModLoader asks for it right after what counts anew each tick.
					if (H("ModifyMaxStats") is { } ms) { string n = "most_" + Snake(t.Name); statics[n] = $"fn {n}(p: Player) {{ let (mut life, mut mana) = (1.0f32, 1.0f32); unfixed(); {ms}(p, &mut life, &mut mana); p.put(player::LIFE_MAX, ((p.whole(player::LIFE_MAX) as f32 + fixed(0)) * life + fixed(1)) as i32); p.put(player::MANA_MAX, ((p.whole(player::MANA_MAX) as f32 + fixed(2)) * mana + fixed(3)) as i32); }}"; most.Add(n); } break;
				}
			}
			if (!all && its == "Projectile" && Own(t, "ModifyHitNPC") is { IsOverride: true }) opened = true;
		}
		reset.AddRange(most); for (int i = 0; i < onHits.Count; i++) onHits[i] = (onHits[i].Sign, onHits[i].Line.Replace("SIDE", onHits[i].Sign == HAND_HIT ? "Player(p).whole(player::DIRECTION)" : "Projectile(p).whole(projectile::DIRECTION)"));
	}
	void BlowsOut(Action<string, string> put)
	{
		string Lines(params List<string>[] of) => string.Concat(of.SelectMany(l => l).Select(l => l + "\n"));
		if (opened || struck.Any(l => l.Count > 0)) put("player_struck(n: i32, projectile: i32, player: i32, damage: i32, knock_back: f32, direction: i32, crit: i32) -> i32", "let (n_, by_, who_) = (Npc(n), Projectile(projectile), Player(player)); let hand_ = if player >= 0 && projectile < 0 { who_.held() } else { Item(-1) }; let mut c = Change::kept(knock_back, direction, crit != 0);\n" + Lines(struck) + "let _ = (n_, by_, who_, hand_);\nc.strike(Npc(n), damage)");
		if (hurts.Append(immune).Append(free).Any(l => l.Count > 0)) put("player_hurts(who: i32, npc: i32, projectile: i32, damage: i32, direction: i32, cooldown: i32, dodgeable: i32) -> i32", "let (who_, npc_, by_) = (Player(who), Npc(npc), Projectile(projectile)); blow_by(npc, projectile);\n" + Lines(immune) + "let mut c = Change::new(0.0, direction, false); c.cooldown = cooldown;\n" + Lines(hurts) + "let _ = (npc_, by_);\nlet Some((hit, back)) = c.hurt(who_, damage) else { return i32::MIN };\nif dodgeable != 0 {\n" + Lines(free) + "}\nlet _ = hit;\nback");
		const string HIT = "let hit = blow_now(damage, direction);\n"; if (dodges.Count > 0) put("player_dodges(who: i32, damage: i32, direction: i32) -> i32", HIT + Lines(dodges) + "0");
		if (hurt.Count + after.Count > 0) put("player_was_hurt(who: i32, damage: i32, direction: i32, _cooldown: i32, after: i32)", "let who_ = Player(who); let by = blown_by();\n" + HIT + "if after == 0 {\n" + Lines(hurt) + "} else {\n" + Lines(after) + "}\nlet _ = (who_, by, hit);");
		if (dies.Count > 0) put("player_die(p: i32) -> i32", Lines(dies) + "1"); if (died.Count > 0) put("player_died(p: i32)", Lines(died));
		foreach (var (n, v, l) in new[] { ("damage", "damage", weapon), ("crit", "crit", crits) }) if (l.Count > 0) put($"player_weapon_{n}(p: i32, at: i32, {v}: f32) -> f32", $"let mut {v} = {v}; let who_ = Player(p); let i_ = if at < 0 {{ who_.held() }} else {{ Item::of(who_, at) }};\n" + (n == "damage" ? "unfixed();\n" : "") + Lines(l) + $"let _ = (who_, i_);\n" + (n == "damage" ? "let d_ = i_.whole(item::DAMAGE) as f32; if d_ > 0.0 { ((d_ + fixed(0)) * damage + fixed(1)) / d_ } else { damage }" : v));
	}
}
