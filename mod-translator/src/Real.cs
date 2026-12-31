// The methods of a mod's whole program (`Whole.cs`) as Rust (`real.rs` beside its `lib.rs`), for `rt/src/whole/real.rs`: each does the steps of its method, with the
// method's places and what lies on its stack as variables of its own; only what a `ref` can lead to lies on the program's stack. Rust has no jumps: the blocks of a
// method are put into each other by which one always comes before which (its dominators), as `loop`s and named blocks to leave. What cannot be written so goes on
// step by step (methods with `catch … when`, those that begin a class, which run once and very long ones).
using System; using System.Collections.Generic; using System.Linq; using System.Text;

partial class Whole
{
	class NoWay : Exception { }
	/// A piece without jumps into it or out of it. `Parts`: text, or the number of the block it goes on with there.
	class Block { public int At, End, Depth = -1, Rank = -1, Over = -1; public List<object> Parts = new(); public List<int> To = new(); public bool Aside, Loop; }
	static int Extra(uint w) => (Op)(w & 255) switch { Op.LDN or Op.STN or Op.C32 or Op.VCALL or Op.NATIVE or Op.LDF or Op.STF or Op.LDS or Op.STS or Op.BOXAT => 1, Op.C64 or Op.NEWOBJ or Op.NEWVAL or Op.PICK => 2, Op.SWITCH => (int)(w >> 8), _ => 0 };
	static string Gives(int back) => back == 0 ? "()" : back == 1 ? "u64" : $"[u64; {back}]";
	static string Given(int n, string a = "a") => string.Concat(Enumerable.Range(0, n).Select(i => $", {a}{i}: u64"));
	static string List(int from, int n, string s = "s") => string.Join(", ", Enumerable.Range(from, n).Select(i => s + i));
	static string Told(int from, int n, string s = "s") => n == 0 ? "" : ", " + List(from, n, s);
	public int AsRust, StepByStep;

	public string Real()
	{
		var o = new StringBuilder("// Made by the mod translator out of the mod's own program.\n#![allow(warnings)]\nuse tmod_rt::whole::{real::*, Real, Vm};\n"); var done = new bool[methods.Count]; var ways = sends.Values.OrderBy(s => s.Id).ToList(); string all = null;
		var writer = new System.Threading.Thread(() =>
		{
			foreach (var m in methods)
			{
				string text = null; if (m.Eh.All(e => e[0] != 3) && m.Code.Count <= 6000 && !m.Key.Contains(".cctor(")) try { text = Function(m, ways); } catch (NoWay) { }
				string sign = $"fn m{m.Id}(v: &mut Vm{Given(m.Args)}) -> {Gives(m.Back)}"; done[m.Id] = text != null;
				if (text != null) { AsRust++; o.Append("// ").Append(m.Key.Split('(')[0].Replace('\n', ' ')).Append('\n').Append(sign).Append(" {\n").Append(text).Append("}\n"); }
				else { StepByStep++; o.Append(sign).Append($" {{ let at = v.old({m.Id}, &[{List(0, m.Args, "a")}]); {(m.Back == 0 ? "" : m.Back == 1 ? "v.r(at)" : "v.rs(at)")} }}\n"); }
			}
			// Which body an object has for a method.
			foreach (var s in ways)
			{
				int n = s.Of.Parameters.Sum(p => Slots(Map(p.Type))) + 1, back = Slots(Map(s.Of.ReturnType)); o.Append($"fn k{s.Id}(v: &mut Vm{Given(n)}) -> {Gives(back)} {{ match v.kind_of(a0) {{ ");
				foreach (var to in s.To.GroupBy(x => x.Value)) { var m = methods[to.Key]; if (m.Args != n || m.Back != back) continue; o.Append(string.Join(" | ", to.Select(x => x.Key))).Append($" => m{m.Id}(v{Told(0, n, "a")}), "); }
				o.Append($"_ => {{ v.no_way(a0); Nothing::NO }} }} }}\n");
			}
			foreach (var m in methods.Where(m => done[m.Id])) o.Append($"fn w{m.Id}(v: &mut Vm, at: usize) {{ let [{List(0, m.Args, "a")}] = v.rs::<{m.Args}>(at); let r = m{m.Id}(v{Told(0, m.Args, "a")}); {(m.Back == 0 ? "" : m.Back == 1 ? "v.w(at, r);" : "v.ws(at, r);")} }}\n");
			o.Append("pub static ALL: &[Option<Real>] = &[").Append(string.Join(", ", methods.Select(m => done[m.Id] ? $"Some(w{m.Id})" : "None"))).Append("];\n"); all = o.ToString();
		}, 1 << 28); writer.Start(); writer.Join(); return all;
	}

	string Function(M m, List<Send> ways)
	{
		var code = m.Code; int size = m.Args + m.Locals, aside = 0, most = 0; var heads = new SortedSet<int> { 0 }; string Place(int n) => m.Shown.Contains(n) ? $"v.r(b + {n})" : $"l{n}"; string Put(int n, string v) => m.Shown.Contains(n) ? $"v.w(b + {n}, {v});" : $"l{n} = {v};";
		foreach (var e in m.Eh) { heads.Add((int)e[1]); heads.Add((int)e[2]); heads.Add((int)e[3]); }
		for (int pc = 0; pc < code.Count;)
		{
			uint w = code[pc]; int a = (int)(w >> 8), next = pc + 1 + Extra(w); switch ((Op)(w & 255))
			{
				case Op.BR or Op.LEAVE: heads.Add(a); heads.Add(next); break; case Op.BRT or Op.BRF: heads.Add(a); heads.Add(next); break; case Op.RET or Op.THROW or Op.RETHROW or Op.ENDFIN or Op.MISS: heads.Add(next); break;
				case Op.SWITCH: for (int i = 0; i < a; i++) heads.Add((int)code[pc + 1 + i]); heads.Add(next); break; case Op.ARRDATA: next += m.Gives[pc] * a; break;
			}
			pc = next;
		}
		// Block `Lands + e`: where what is thrown within the `try` of `Eh[e]` goes.
		var blocks = new Dictionary<int, Block>(); var list = heads.Where(h => h < code.Count).ToList(); for (int i = 0; i < list.Count; i++) blocks[list[i]] = new Block { At = list[i], End = i + 1 < list.Count ? list[i + 1] : code.Count }; const int Lands = 1 << 24;
		int Around(int pc, int after = 0) { for (int i = after; i < m.Eh.Count; i++) if (pc >= m.Eh[i][1] && pc < m.Eh[i][2]) return i; return -1; }
		int Finally(int pc, int to) { for (int i = 0; i < m.Eh.Count; i++) if (m.Eh[i][0] == 1 && pc >= m.Eh[i][1] && pc < m.Eh[i][2] && !(to >= m.Eh[i][1] && to < m.Eh[i][2])) return i; return -1; }
		var open = new Queue<int>(); var goals = m.Eh.Select(_ => new SortedSet<int>()).ToList(); var ends = new Dictionary<int, int>();
		// Which `endfinally` belongs to which: like brackets, as each of them has one.
		var endOf = new Dictionary<int, int>(); { var within = new Stack<int>(); for (int pc = 0; pc < code.Count;) { uint w = code[pc]; for (int i = 0; i < m.Eh.Count; i++) if (m.Eh[i][0] is 1 or 2 && m.Eh[i][3] == pc) within.Push(i); if ((Op)(w & 255) == Op.ENDFIN) endOf[pc] = within.Count > 0 ? within.Pop() : throw new NoWay(); pc += 1 + Extra(w) + ((Op)(w & 255) == Op.ARRDATA ? m.Gives[pc] * (int)(w >> 8) : 0); } if (within.Count > 0) throw new NoWay(); }
		void Reach(int at, int depth) { if (at >= Lands) { if (!blocks.ContainsKey(at)) blocks[at] = new Block { At = at, Aside = true }; } if (!blocks.TryGetValue(at, out var b)) throw new NoWay(); if (b.Depth < 0) { b.Depth = depth; open.Enqueue(at); } else if (b.Depth != depth) throw new NoWay(); }
		Block now = null; void Say(string s) => now.Parts.Add(s); void Go(int to, int depth) { Reach(to, depth); now.Parts.Add(to); if (!now.To.Contains(to)) now.To.Add(to); }
		// Something was thrown at `pc` and waits.
		void Out(int pc, bool here = true) { if (here) Say($"v.went({m.Id}); "); int e = Around(pc); if (e < 0) Say("return Nothing::NO; "); else Go(Lands + e, 0); }
		void Leave(int pc, int to) { int e = Finally(pc, to); if (e < 0) { Go(to, 0); return; } if (goals[e].Add(to)) foreach (var x in ends.Where(x => x.Value == e).ToList()) if (blocks[x.Key].Depth >= 0) { open.Enqueue(x.Key); } Say($"p{e} = {to + 1}; "); Go((int)m.Eh[e][3], 0); }
		void Write(Block b)
		{
			now = b; b.Parts.Clear(); b.To.Clear(); int d = b.Depth;
			if (b.At >= Lands)
			{
				int e = b.At - Lands; var x = m.Eh[e]; int at = (int)x[3]; Say("v.back_to(own); "); if (x[0] != 0) { Say($"e{e} = v.taken(); p{e} = 0; "); Go(at, 0); return; }
				Say($"if v.thrown_is({x[4]}) {{ s0 = v.catches(); "); most = Math.Max(most, 1); Go(at, 1); Say("} "); int next = Around((int)x[1], e + 1); if (next < 0) Say("return Nothing::NO; "); else Go(Lands + next, 0); return;
			}
			string S(int i) => i < 0 ? throw new NoWay() : "s" + i; void Up(int n) { d += n; most = Math.Max(most, d); }
			for (int pc = b.At; pc < b.End;)
			{
				int at = pc; uint w = code[pc]; int a = (int)(w >> 8), x1 = pc + 1 < code.Count ? (int)code[pc + 1] : 0, x2 = pc + 2 < code.Count ? (int)code[pc + 2] : 0; pc += 1 + Extra(w); if (d < 0) throw new NoWay();
				void Check() { Say("if v.bad() { "); Out(at); Say("}\n"); } void Wrong(string when, int why) { Say($"if {when} {{ v.wrong({m.Id}, {why}); "); Out(at); Say("}\n"); }
				// `let Some(x) = … else`, into what lies from `to` on.
				void Asked(string what, int to, int n, int why) { Say($"let Some({(n == 1 ? "x0" : "[" + List(0, n, "x") + "]")}) = {what} else {{ v.wrong({m.Id}, {why}); "); Out(at); Say("}; " + string.Concat(Enumerable.Range(0, n).Select(i => $"s{to + i} = x{i}; ")) + "\n"); }
				void Answer(string call, int to, int back) { Say(back == 0 ? call + "; " : back == 1 ? $"s{to} = {call}; " : $"let [{List(0, back, "x")}] = {call}; " + string.Concat(Enumerable.Range(0, back).Select(i => $"s{to + i} = x{i}; "))); Check(); }
				switch ((Op)(w & 255))
				{
					case Op.NOP: break; case Op.LD: Up(1); Say($"{S(d - 1)} = {Place(a)};\n"); break; case Op.LDN: for (int i = 0; i < x1; i++) { Up(1); Say($"{S(d - 1)} = {Place(a + i)}; "); } Say("\n"); break;
					case Op.ST: d--; Say(Put(a, S(d)) + "\n"); break; case Op.STN: d -= x1; for (int i = 0; i < x1; i++) Say(Put(a + i, S(d + i)) + " "); Say("\n"); break;
					case Op.LDA: Up(1); Say($"{S(d - 1)} = (b + {a}) as u64;\n"); break; case Op.C32: Up(1); Say($"{S(d - 1)} = {(uint)x1};\n"); break; case Op.C64: Up(1); Say($"{S(d - 1)} = {(uint)x1 | (ulong)(uint)x2 << 32};\n"); break; case Op.STR: Up(1); Say($"{S(d - 1)} = v.word({a});\n"); break;
					case Op.DUP: for (int i = 0; i < a; i++) { Up(1); Say($"{S(d - 1)} = {S(d - 1 - a)}; "); } break; case Op.POP: d -= a; break;
					case Op.BIN: d--; if (a / 4 is 3 or 4 or 10 or 11 && a % 4 < 2) Wrong(a % 4 == 0 ? $"{S(d)} as u32 == 0" : $"{S(d)} == 0", 0); Say($"{S(d - 1)} = bin::<{a}>({S(d - 1)}, {S(d)});\n"); break;
					case Op.CMP: d--; Say($"{S(d - 1)} = cmp::<{a}>({S(d - 1)}, {S(d)});\n"); break; case Op.NEG: Say($"{S(d - 1)} = neg_of({a}, {S(d - 1)});\n"); break; case Op.NOT: Say($"{S(d - 1)} = not_of({a}, {S(d - 1)});\n"); break; case Op.CONV: Say($"{S(d - 1)} = conv::<{a}>({S(d - 1)});\n"); break;
					case Op.BR: Go(a, d); return; case Op.BRT or Op.BRF: d--; Say($"if {S(d)} {((Op)(w & 255) == Op.BRT ? "!=" : "==")} 0 {{ "); Go(a, d); Say("}\n"); break;
					case Op.SWITCH: d--; Say($"match {S(d)} as u32 {{ "); for (int i = 0; i < a; i++) { Say($"{i} => {{ "); Go((int)code[at + 1 + i], d); Say("} "); } Say("_ => {} }\n"); break;
					case Op.CALL: { var t = methods[a]; d -= t.Args; S(d); Answer($"m{a}(v{Told(d, t.Args)})", d, t.Back); Up(t.Back); break; }
					case Op.VCALL: { int back = Slots(Map(ways[a].Of.ReturnType)); d -= x1 + 1; S(d); Answer($"k{a}(v{Told(d, x1 + 1)})", d, back); Up(back); break; }
					case Op.NATIVE: { int back = x1 >> 16, n = x1 & 0xffff; d -= n; if (d < 0) throw new NoWay(); Answer(back == 0 ? $"v.native({a}, [{List(d, n)}])" : $"v.native({a}, [{List(d, n)}])", d, back); Up(back); break; }
					case Op.RET: if (d < m.Back) throw new NoWay(); Say((aside > 0 ? "v.back_to(b); " : "/*b*/") + "return " + (m.Back == 0 ? "" : m.Back == 1 ? S(d - 1) : "[" + List(d - m.Back, m.Back) + "]") + ";\n"); return;
					case Op.NEWOBJ: { var t = methods[x1]; d -= x2; S(d); Say($"let o = v.made({a}); "); Answer($"m{x1}(v, o{Told(d, x2)})", d, t.Back); if (t.Back != 0 || t.Args != x2 + 1) throw new NoWay(); Up(1); Say($"{S(d - 1)} = o;\n"); break; }
					case Op.NEWVAL: { var t = methods[x1]; if (t.Back != 0 || t.Args != x2 + 1) throw new NoWay(); d -= x2; S(d); aside = Math.Max(aside, a); Say($"let o = b + {size}; v.ws(o, [0; {a}]); "); Answer($"m{x1}(v, o as u64{Told(d, x2)})", d, 0); Up(a); Say($"let [{List(0, a, "x")}] = v.rs(o); " + string.Concat(Enumerable.Range(0, a).Select(i => $"s{d - a + i} = x{i}; ")) + "\n"); break; }
					case Op.LDF: d--; S(d); if (x1 == 1) Asked($"v.get({S(d)}, {a})", d, 1, 1); else Asked($"v.gets::<{x1}>({S(d)}, {a})", d, x1, 1); Up(x1); break;
					case Op.STF: d -= x1 + 1; Wrong($"!v.set({S(d)}, {a}, [{List(d + 1, x1)}])", 2); break; case Op.ADDA: Wrong($"{S(d - 1)} == 0", 1); Say($"{S(d - 1)} += {a};\n"); break;
					case Op.PICK: d -= a; S(d); for (int i = 0; i < x2; i++) Say($"s{d + i} = s{d + x1 + i}; "); Up(x2); break;
					case Op.LDS: Say($"let [{List(0, x1, "x")}] = v.fixed::<{x1}>({a}); " + string.Concat(Enumerable.Range(0, x1).Select(i => $"s{d + i} = x{i}; ")) + "\n"); Up(x1); break; case Op.STS: d -= x1; S(d); Say($"v.fix({a}, [{List(d, x1)}]);\n"); break;
					case Op.LDSA: Up(1); Say($"{S(d - 1)} = {1ul << 63 | 1ul << 32 | (uint)a};\n"); break; case Op.INIT: Say($"if !v.begun({a}) {{ v.begins({a}); "); Check(); Say("}\n"); break;
					case Op.NEWARR: Asked($"v.new_list({a}, {S(d - 1)})", d - 1, 1, 4); break; case Op.LDLEN: Asked($"v.length({S(d - 1)}, {a})", d - 1, 1, 1); break;
					case Op.LDELEM: d -= 2; S(d); Say($"let [{List(0, a, "x")}] = match v.of_list::<{a}>({S(d)}, {S(d + 1)}) {{ Some(x) => x, None => {{ v.wrong({m.Id}, 5); "); Out(at); Say("} }; " + string.Concat(Enumerable.Range(0, a).Select(i => $"s{d + i} = x{i}; ")) + "\n"); Up(a); break;
					case Op.STELEM: d -= a + 2; Wrong($"!v.to_list({S(d)}, {S(d + 1)}, [{List(d + 2, a)}])", 5); break; case Op.LDELEMA: d--; Asked($"v.place_in({S(d - 1)}, {S(d)}, {a})", d - 1, 1, 5); break;
					case Op.ISINST: Say($"if {S(d - 1)} != 0 && !v.fits({S(d - 1)}, {a}) {{ {S(d - 1)} = 0; }}\n"); break; case Op.CAST: Wrong($"{S(d - 1)} != 0 && !v.fits({S(d - 1)}, {a})", 7); break;
					case Op.BOX: { int n = types[a].Size; d -= n; S(d); Say($"s{d} = v.boxed({a}, &[{List(d, n)}]);\n"); Up(1); break; } case Op.BOXN: { int n = types[a].Size; d -= n + 1; S(d); Say($"s{d} = if s{d} == 0 {{ 0 }} else {{ v.boxed({a}, &[{List(d + 1, n)}]) }};\n"); Up(1); break; }
					case Op.UNBOXN: { d--; S(d); int n = a; Say($"let (y, [{List(0, n, "x")}]) = match v.unboxed::<{n}>(s{d}) {{ Some(x) => (1, x), None => (0, [0; {n}]) }}; s{d} = y; " + string.Concat(Enumerable.Range(0, n).Select(i => $"s{d + 1 + i} = x{i}; ")) + "\n"); Up(n + 1); break; }
					case Op.ZERO: d--; Wrong($"!v.emptied({S(d)}, {a})", 2); break; case Op.LDVF: Asked($"v.way({a}, {S(d - 1)})", d - 1, 1, 3); break; case Op.NEWDEL: d--; Say($"{S(d - 1)} = v.boxed({a}, &[{S(d - 1)}, {S(d)}]);\n"); break;
					case Op.DELINV: { int back = m.Gives[at]; d -= a + 1; S(d); Say($"let at = v.invoke(s{d}, &[{List(d + 1, a)}]); "); Check(); Say(string.Concat(Enumerable.Range(0, back).Select(i => $"s{d + i} = v.r(at + {i}); ")) + "\n"); Up(back); break; }
					case Op.THROW: Say($"v.thrown({S(d - 1)}); "); Out(at); return; case Op.RETHROW: Say("v.thrown(c); "); Out(at); return; case Op.LEAVE: Leave(at, a); return;
					case Op.ENDFIN: { int e = endOf[at]; ends[b.At] = e; Say($"match p{e} {{ "); foreach (int to in goals[e].ToList()) { Say($"{to + 1} => {{ "); Leave(at, to); Say("} "); } Say($"_ => {{}} }} v.thrown(e{e}); "); Out(at, false); return; }
					case Op.CATCH: Say($"c = {S(d - 1)};\n"); break; case Op.MISS: Say($"v.not_known({a}); "); Out(at); return;
					case Op.ARRDATA: { int n = m.Gives[at]; d--; Say($"v.filled({S(d)}, &[{string.Join(", ", Enumerable.Range(0, n).Select(i => a == 2 ? code[at + 1 + i * 2] | (ulong)code[at + 2 + i * 2] << 32 : code[at + 1 + i]))}]);\n"); pc += n * a; break; }
					case Op.DEREF: Asked($"v.get({S(d - 1 - a)}, 0)", d - 1 - a, 1, 1); break; case Op.BOXAT: Asked($"v.box_at({S(d - 1 - a)}, {x1})", d - 1 - a, 1, 1); break;
					default: throw new NoWay();
				}
			}
			Go(b.End, d);
		}
		if (code.Count == 0) throw new NoWay(); Reach(0, 0); while (open.TryDequeue(out int next)) Write(blocks[next]);

		// Which block always comes before which: the nearest such one of each (`Over`), in the order they are reached.
		var order = new List<Block>(); var seen = new HashSet<int>(); void Walk(Block b) { if (!seen.Add(b.At)) return; foreach (int to in b.To) Walk(blocks[to]); order.Add(b); } Walk(blocks[0]); order.Reverse(); for (int i = 0; i < order.Count; i++) order[i].Rank = i;
		var from = order.Select(_ => new List<int>()).ToList(); foreach (var b in order) foreach (int to in b.To) from[blocks[to].Rank].Add(b.Rank); order[0].Over = 0;
		for (bool changes = true; changes;) { changes = false; for (int i = 1; i < order.Count; i++) { int best = -1; foreach (int p in from[i]) if (order[p].Over >= 0) { if (best < 0) best = p; else { int x = p, y = best; while (x != y) { while (x > y) x = order[x].Over; while (y > x) y = order[y].Over; } best = x; } } if (order[i].Over != best) { order[i].Over = best; changes = true; } } }
		bool Before(int x, int y) { while (y > x) y = order[y].Over; return x == y; }
		// A loop that is begun in its middle (`yield return` within one) has no such order: its blocks stand beside each other, and a number says which comes next.
		bool twisted = false; var joins = new bool[order.Count]; var under = order.Select(_ => new List<int>()).ToList(); for (int i = 0; i < order.Count; i++) { int ahead = 0; foreach (int p in from[i]) if (p >= i) { if (!Before(i, p)) twisted = true; order[i].Loop = true; } else ahead++; joins[i] = i > 0 && (ahead > 1 || order[i].Aside); }
		// Where a block goes on with the same one in several places (both ways of an `if`), it can only be left for it.
		foreach (var b in order) foreach (var g in b.Parts.OfType<int>().GroupBy(x => x)) if (g.Count() > 1 && blocks[g.Key].Rank > b.Rank) joins[blocks[g.Key].Rank] = true;
		for (int i = 1; i < order.Count; i++) if (joins[i]) under[order[i].Over].Add(i);
		var o = new StringBuilder(); int deep = 0;
		void Tree(int i) { if (++deep > 1500) throw new NoWay(); var b = order[i]; if (b.Loop) o.Append($"'l{i}: loop {{\n"); var y = under[i]; for (int k = y.Count - 1; k >= 0; k--) o.Append($"'b{y[k]}: {{\n"); Parts(b, i); foreach (int k in y) { o.Append("}\n"); Tree(k); } if (b.Loop) o.Append("}\n"); deep--; }
		void Parts(Block b, int i) { foreach (object p in b.Parts) if (p is string s) o.Append(s); else if (twisted) o.Append($"next = {blocks[(int)p].Rank}; continue 'top; "); else { int to = blocks[(int)p].Rank; if (to <= i) o.Append($"continue 'l{to}; "); else if (joins[to]) o.Append($"break 'b{to}; "); else Tree(to); } }
		if (twisted) { o.Append("let mut next = 0u32; 'top: loop { match next {\n"); for (int i = 0; i < order.Count; i++) { o.Append($"{(i + 1 < order.Count ? i : "_")} => {{\n"); Parts(order[i], i); o.Append("}\n"); } o.Append("} }\n"); } else Tree(0); bool frame = aside > 0 || m.Shown.Count > 0; var top = new StringBuilder();
		if (frame) { top.Append($"let b = v.here(); if !v.room({size + aside}) {{ v.wrong({m.Id}, 6); return Nothing::NO; }}\n"); foreach (int n in m.Shown.OrderBy(n => n)) top.Append($"v.w(b + {n}, {(n < m.Args ? "a" + n : "0")}); "); }
		for (int n = 0; n < size; n++) if (!m.Shown.Contains(n)) top.Append($"let mut l{n}: u64 = {(n < m.Args ? "a" + n : "0")}; "); for (int n = 0; n < most; n++) top.Append($"let mut s{n}: u64 = 0; "); for (int e = 0; e < m.Eh.Count; e++) if (m.Eh[e][0] != 0) top.Append($"let mut p{e}: u32 = 0; let mut e{e}: u64 = 0; "); if (m.Eh.Count > 0) top.Append("let mut c: u64 = 0; ");
		if (m.Eh.Count > 0) top.Append("let own = v.here(); "); string body = o.ToString().Replace("/*b*/return", frame ? "v.back_to(b); return" : "return"); return top.Append('\n').Append(body).Append("Nothing::NO\n").ToString();
	}
}
