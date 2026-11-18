// plans/15: Roslyn rewriter for the Entity field conversion.
//
//   rewriter --rsp <refs.rsp> --mode report
//   rewriter --rsp <refs.rsp> --mode stageA [--apply]
//   rewriter --rsp <refs.rsp> --mode stageB [--apply]
//
// The input is the same response file tools/build-server.sh writes: the same sources, references and defines, so the
// semantic model here is the one the build compiles against. Field identity is resolved by symbol, not by name, so
// Dust.position or Item.type are never touched.
//
// Stage A rewrites struct-field mutation (`e.position.X = v`, `e.velocity.Y += v`, `e.position.X++`) into a
// read-modify-write block. It is behaviour-preserving while the fields are still fields.
// Stage B converts each of the 14 Entity fields into a property over a private backing field. Nothing else.
//
// Default is a dry run: it prints the counts and writes the sites to the report file. --apply writes the files.
// Sites the rewriter cannot prove safe are reported as MANUAL and are never rewritten; --apply refuses if any exist.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.CSharp.Syntax;

internal static class Program
{
	private static string[] StructFieldNames;

	// Hand-decided rewrites: (file suffix, exact text, replacement, line). `velocity.X = (velocity.Y = 0f);` is an
	// assignment used as a value. The replacement is the two assignments, Y then X, in the copy-in/copy-out form that
	// Stage A emits for struct mutations. As plain `velocity.Y = 0f;` statements, a second run would treat them as new
	// struct mutations and rewrite them, so the tree would not be a fixed point.
	private static readonly (string, string, string, int)[] ManualEdits =
	{
		("Projectile.cs", "velocity.X = (velocity.Y = 0f);",
			"{\n\t\t\t\t\t\tvar __rw_e = this;\n\t\t\t\t\t\tvar __rw_v = 0f;\n\t\t\t\t\t\tvar __rw_p = __rw_e.velocity;\n\t\t\t\t\t\t__rw_p.Y = __rw_v;\n\t\t\t\t\t\t__rw_e.velocity = __rw_p;\n\t\t\t\t\t}\n\t\t\t\t\t{\n\t\t\t\t\t\tvar __rw_e = this;\n\t\t\t\t\t\tvar __rw_v = 0f;\n\t\t\t\t\t\tvar __rw_p = __rw_e.velocity;\n\t\t\t\t\t\t__rw_p.X = __rw_v;\n\t\t\t\t\t\t__rw_e.velocity = __rw_p;\n\t\t\t\t\t}", 24775),
	};

	// Callees checked by reading their bodies (see the plans/15 decisions in LOG.md). Each one reads its ref parameter
	// and nothing reached through the owning entity during the call, so copy-in/copy-out is exact.
	private static readonly HashSet<string> AllowedRefCallees = new HashSet<string>
	{
		"StepDown", "StepUp", "ApplyKnockback", "Swap", "ApplyConveyorBeltMovementToVelocity", "TrackCollision",
	};

	private static string CalleeName(ArgumentSyntax arg)
	{
		var inv = arg.Ancestors().OfType<InvocationExpressionSyntax>().FirstOrDefault();
		if (inv == null) return "?";
		var e = inv.Expression;
		if (e is MemberAccessExpressionSyntax m) return m.Name.Identifier.ValueText;
		if (e is IdentifierNameSyntax i) return i.Identifier.ValueText;
		return "?";
	}

	private static int Main(string[] args)
	{
		string rsp = null, mode = "report", reportPath = null;
		bool apply = false;
		for (int i = 0; i < args.Length; i++)
		{
			switch (args[i])
			{
				case "--rsp": rsp = args[++i]; break;
				case "--mode": mode = args[++i]; break;
				case "--report": reportPath = args[++i]; break;
				case "--apply": apply = true; break;
				default: Console.Error.WriteLine("unknown argument " + args[i]); return 2;
			}
		}
		if (rsp == null || !File.Exists(rsp)) { Console.Error.WriteLine("--rsp <refs.rsp> is required"); return 2; }
		if (mode != "report" && mode != "stageA" && mode != "stageB") { Console.Error.WriteLine("--mode report|stageA|stageB"); return 2; }

		var refs = new List<string>();
		var sources = new List<string>();
		var defines = new List<string>();
		foreach (var raw in File.ReadAllLines(rsp))
		{
			var line = raw.Trim();
			if (line.Length == 0) continue;
			if (line.StartsWith("-r:")) refs.Add(line.Substring(3));
			else if (line.StartsWith("-define:")) defines.AddRange(line.Substring(8).Split(';'));
			else if (line.StartsWith("-")) continue;
			else sources.Add(line);
		}
		if (sources.Count == 0) { Console.Error.WriteLine("no sources in " + rsp); return 2; }

		var parseOptions = new CSharpParseOptions(LanguageVersion.Latest, preprocessorSymbols: defines);
		var trees = new List<SyntaxTree>();
		var texts = new Dictionary<string, string>();
		foreach (var path in sources)
		{
			var text = File.ReadAllText(path);
			texts[path] = text;
			trees.Add(CSharpSyntaxTree.ParseText(text, parseOptions, path));
		}
		var metaRefs = refs.Where(File.Exists).Distinct().Select(r => MetadataReference.CreateFromFile(r)).ToList();
		var compilation = CSharpCompilation.Create("TerrariaServerRewrite", trees, metaRefs,
			new CSharpCompilationOptions(OutputKind.DynamicallyLinkedLibrary, allowUnsafe: true));

		var entity = compilation.GetTypeByMetadataName("Terraria.Entity");
		if (entity == null) { Console.Error.WriteLine("Terraria.Entity not found in the compilation"); return 3; }
		var fields = entity.GetMembers().OfType<IFieldSymbol>().Where(f => !f.IsStatic).ToList();
		if (fields.Count != 14) { Console.Error.WriteLine("expected 14 Entity instance fields, found " + fields.Count + "; stopping"); return 3; }
		var fieldSet = new HashSet<IFieldSymbol>(fields);
		StructFieldNames = fields.Where(f => f.Type.Name == "Vector2").Select(f => f.Name).ToArray();

		var counts = new SortedDictionary<string, int>();
		var sites = new List<Site>();
		foreach (var tree in trees)
		{
			var model = compilation.GetSemanticModel(tree);
			foreach (var node in tree.GetRoot().DescendantNodes().OfType<SimpleNameSyntax>())
			{
				// A field access is either `expr.field` (the name part of a member access) or a bare `field` (implicit this).
				var sym = model.GetSymbolInfo(node).Symbol as IFieldSymbol;
				if (sym == null || !fieldSet.Contains(sym.OriginalDefinition)) continue;
				var access = ClassifyAccess(node, sym);
				counts[access.Category] = counts.GetValueOrDefault(access.Category) + 1;
				sites.Add(access);
			}
		}

		var report = new StringBuilder();
		report.AppendLine("Entity field access sites, by category (" + sites.Count + " total):");
		foreach (var kv in counts) report.AppendLine("  " + kv.Key.PadRight(28) + kv.Value);
		report.AppendLine();
		foreach (var s in sites.Where(s => s.Category != "plain-read" && s.Category != "plain-assign"))
		{
			report.AppendLine(s.Category + "  " + Rel(s.File) + ":" + s.Line + "  " + s.Note);
		}
		Console.Write(report.ToString());
		if (reportPath != null) File.WriteAllText(reportPath, report.ToString());
		if (mode == "report") return 0;

		var manual = sites.Where(s => s.Category == "struct-mutate-manual" || s.Category == "ref-out-manual" || s.Category == "address-of").ToList();
		if (mode == "stageA")
		{
			var edits = new List<(string file, int start, int length, string text)>();
			bool OwnedByManualEdit(string file, int line) => ManualEdits.Any(me => file.EndsWith(me.Item1) && me.Item4 == line);
			foreach (var s in sites.Where(s => s.Category == "struct-mutate" && !OwnedByManualEdit(s.File, s.Line)))
			{
				edits.Add((s.File, s.StmtStart, s.StmtLength, s.Replacement));
			}
			// Manual edits, each decided by hand (plans/15). The text must occur exactly once, or nothing is written.
			foreach (var me in ManualEdits)
			{
				var file = texts.Keys.First(k => k.EndsWith(me.Item1));
				var at = texts[file].IndexOf(me.Item2, StringComparison.Ordinal);
				// Already applied (a second run): the replacement is present and the original is gone. Nothing to do.
				if (at < 0 && texts[file].Contains(me.Item3)) { continue; }
				if (at < 0 || texts[file].IndexOf(me.Item2, at + 1, StringComparison.Ordinal) >= 0)
				{
					Console.Error.WriteLine("stageA: manual edit text in " + me.Item1 + " is not unique or not found; nothing written"); return 4;
				}
				edits.Add((file, at, me.Item2.Length, me.Item3));
			}
			manual = manual.Where(m => !ManualEdits.Any(me => m.File.EndsWith(me.Item1) && me.Item4 == m.Line)).ToList();
			if (manual.Count > 0) { Console.Error.WriteLine("stageA: " + manual.Count + " site(s) need a manual decision; nothing written"); return 4; }
			var copies = sites.Where(s => s.Category == "ref-out-copy").ToList();
			int ids = 0;
			foreach (var g in copies.GroupBy(c => c.Stmt))
			{
				var stmt = g.Key;
				var text = stmt.SyntaxTree.GetText().ToString();
				var indent = Indent(text, stmt.SpanStart);
				var pre = new StringBuilder();
				var post = new StringBuilder();
				foreach (var c in g)
				{
					int n = ids++;
					pre.Append(indent + "var __rw_e" + n + " = " + c.Receiver + ";\n");
					pre.Append(indent + "var __rw_p" + n + " = __rw_e" + n + "." + c.Field + ";\n");
					post.Append("\n" + indent + "__rw_e" + n + "." + c.Field + " = __rw_p" + n + ";");
					// The argument `ref E.F` becomes `ref __rw_pN`.
					var argSpan = c.Arg.Span;
					edits.Add((c.File, argSpan.Start, argSpan.Length, c.Arg.RefKindKeyword + " __rw_p" + n));
				}
				edits.Add((g.First().File, stmt.SpanStart, 0, pre.ToString()));
				edits.Add((g.First().File, stmt.Span.End, 0, post.ToString()));
			}
			return Apply(edits, texts, apply, "stageA");
		}
		else
		{
			// Stage B: rewrite the Entity field declarations. Needs stage A done (no struct-mutate sites left).
			if (sites.Any(s => s.Category == "struct-mutate")) { Console.Error.WriteLine("stageB: struct mutations remain; run stageA first"); return 4; }
			if (manual.Count > 0) { Console.Error.WriteLine("stageB: " + manual.Count + " site(s) need a manual decision; nothing written"); return 4; }
			var edits = new List<(string file, int start, int length, string text)>();
			foreach (var tree in trees)
			{
				if (System.IO.Path.GetFileName(tree.FilePath) != "Entity.cs") continue;
				var root = tree.GetRoot();
				var cls = root.DescendantNodes().OfType<ClassDeclarationSyntax>().First(c => c.Identifier.ValueText == "Entity");
				foreach (var decl in cls.Members.OfType<FieldDeclarationSyntax>())
				{
					if (decl.Modifiers.Any(m => m.ValueText == "static" || m.ValueText == "const" || m.ValueText == "readonly"))
					{
						Console.Error.WriteLine("stageB: unexpected modifier at " + tree.FilePath + ":" + decl.GetLocation().GetLineSpan().StartLinePosition.Line); return 4;
					}
					var indent = Indent(texts[tree.FilePath], decl.SpanStart);
					var type = decl.Declaration.Type.ToString();
					var pieces = new List<string>();
					foreach (var v in decl.Declaration.Variables)
					{
						var name = v.Identifier.ValueText;
						var init = v.Initializer != null ? " " + v.Initializer.ToString() : "";
						pieces.Add("private " + type + " _" + name + init + ";");
						pieces.Add("public " + type + " " + name + " { get => _" + name + "; set => _" + name + " = value; }");
					}
					var text = string.Join("\n" + indent, pieces);
					edits.Add((tree.FilePath, decl.SpanStart, decl.Span.Length, text));
				}
			}
			return Apply(edits, texts, apply, "stageB");
		}
	}

	private static string Rel(string p)
	{
		var i = p.IndexOf("/server/");
		return i >= 0 ? p.Substring(i + 1) : p;
	}

	private static string Indent(string text, int position)
	{
		int lineStart = position;
		while (lineStart > 0 && text[lineStart - 1] != '\n') lineStart--;
		int end = lineStart;
		while (end < text.Length && (text[end] == '\t' || text[end] == ' ')) end++;
		return text.Substring(lineStart, end - lineStart);
	}

	private static int Apply(List<(string file, int start, int length, string text)> edits, Dictionary<string, string> texts, bool apply, string stage)
	{
		var byFile = edits.GroupBy(e => e.file);
		// Refuse overlapping edits. Two edits on the same text corrupt the file silently; a failure here writes nothing.
		foreach (var g in byFile)
		{
			var ordered = g.OrderBy(e => e.start).ThenBy(e => e.length).ToList();
			for (int i = 1; i < ordered.Count; i++)
			{
				var prev = ordered[i - 1];
				var cur = ordered[i];
				if (prev.start + prev.length > cur.start)
				{
					Console.Error.WriteLine(stage + ": overlapping edits in " + g.Key + " at offsets " + prev.start + " and " + cur.start + "; nothing written");
					return 4;
				}
			}
		}
		int total = 0;
		foreach (var g in byFile)
		{
			var text = texts[g.Key];
			// Apply from the end so earlier offsets stay valid.
			foreach (var e in g.OrderByDescending(e => e.start))
			{
				text = text.Substring(0, e.start) + e.text + text.Substring(e.start + e.length);
			}
			total += g.Count();
			if (apply) File.WriteAllText(g.Key, text);
		}
		Console.WriteLine(stage + (apply ? " applied" : " would apply") + ": " + total + " edit(s) in " + byFile.Count() + " file(s)");
		return 0;
	}

	private sealed class Site
	{
		public string Category;
		public string File;
		public int Line;
		public string Note;
		public int StmtStart;
		public int StmtLength;
		public string Replacement;
		public StatementSyntax Stmt;
		public ArgumentSyntax Arg;
		public string Receiver;
		public string Field;
	}

	private static Site ClassifyAccess(SimpleNameSyntax name, IFieldSymbol field)
	{
		var file = name.SyntaxTree.FilePath;
		var line = name.GetLocation().GetLineSpan().StartLinePosition.Line + 1;
		// The field-access expression: `recv.field` if the name is the Name of a member access, else the bare name.
		ExpressionSyntax access = name;
		if (name.Parent is MemberAccessExpressionSyntax ma && ma.Name == name) access = ma;
		var parent = access.Parent;

		// `field.Member` where the field is a struct: the member is the mutated part.
		if (parent is MemberAccessExpressionSyntax sub && sub.Expression == access && StructFieldNames.Contains(field.Name))
		{
			var member = sub.Parent;
			if (member is InvocationExpressionSyntax) return MakeSite("struct-method", file, line, field.Name + "." + sub.Name + "(...) on a struct field");
			var target = member as AssignmentExpressionSyntax;
			bool incdec = member is PrefixUnaryExpressionSyntax pu && (pu.IsKind(SyntaxKind.PreIncrementExpression) || pu.IsKind(SyntaxKind.PreDecrementExpression))
				|| member is PostfixUnaryExpressionSyntax po && (po.IsKind(SyntaxKind.PostIncrementExpression) || po.IsKind(SyntaxKind.PostDecrementExpression));
			if (target != null && target.Left == sub || incdec)
			{
				var stmt = member.Ancestors().OfType<ExpressionStatementSyntax>().FirstOrDefault();
				var direct = member.Parent is ExpressionStatementSyntax;
				if (!direct || stmt == null)
				{
					return MakeSite("struct-mutate-manual", file, line, field.Name + "." + sub.Name + " mutated in an expression or with a non-pure receiver");
				}
				bool simpleAssign = target != null && target.IsKind(SyntaxKind.SimpleAssignmentExpression);
				bool rhsOk = simpleAssign || incdec || (target != null && Pure(target.Right));
				if (!rhsOk) return MakeSite("struct-mutate-manual", file, line, field.Name + "." + sub.Name + " compound assignment with a right-hand side that has side effects");
				return StructMutation(access, sub, field, target, stmt, file, line);
			}
		}

		// A field passed by ref/out. Only the copy-in/copy-out form is accepted, and only for callees whose bodies were
		// checked (plans/15 decisions): they read the field only through the ref parameter, so a local copy written back
		// after the statement is exact. Anything else stays MANUAL.
		if (parent is ArgumentSyntax arg && arg.RefKindKeyword.Kind() != SyntaxKind.None)
		{
			var callee = CalleeName(arg);
			var stmt = arg.Ancestors().OfType<StatementSyntax>().FirstOrDefault();
			bool stmtOk = stmt is ExpressionStatementSyntax || stmt is LocalDeclarationStatementSyntax;
			stmtOk = stmtOk && (stmt.Parent is BlockSyntax || stmt.Parent is SwitchSectionSyntax);
			stmtOk = stmtOk && !stmt.DescendantTokens().Any(t => t.IsKind(SyntaxKind.ReturnKeyword) || t.IsKind(SyntaxKind.BreakKeyword) || t.IsKind(SyntaxKind.ContinueKeyword) || t.IsKind(SyntaxKind.ThrowKeyword) || t.IsKind(SyntaxKind.GotoKeyword) || t.IsKind(SyntaxKind.YieldKeyword));
			bool lambda = arg.Ancestors().Any(a => a is LambdaExpressionSyntax || a is AnonymousMethodExpressionSyntax);
			if (AllowedRefCallees.Contains(callee) && stmtOk && !lambda && PureReceiver(access))
			{
				var site = MakeSite("ref-out-copy", file, line, field.Name + " passed as " + arg.RefKindKeyword + " to " + callee);
				site.Stmt = stmt;
				site.Arg = arg;
				site.Receiver = access is MemberAccessExpressionSyntax rma ? RecvText(rma.Expression) : "this";
				site.Field = field.Name;
				return site;
			}
			return MakeSite("ref-out-manual", file, line, field.Name + " passed as " + arg.RefKindKeyword + " to " + callee + " (not allow-listed or not statement-level)");
		}
		if (parent is PrefixUnaryExpressionSyntax addr && addr.IsKind(SyntaxKind.AddressOfExpression))
		{
			return MakeSite("address-of", file, line, "&" + field.Name);
		}
		if (parent is AssignmentExpressionSyntax asg && asg.Left == access) return MakeSite("plain-assign", file, line, field.Name);
		if (parent is PrefixUnaryExpressionSyntax inc && (inc.IsKind(SyntaxKind.PreIncrementExpression) || inc.IsKind(SyntaxKind.PreDecrementExpression))) return MakeSite("plain-assign", file, line, field.Name);
		if (parent is PostfixUnaryExpressionSyntax inc2 && (inc2.IsKind(SyntaxKind.PostIncrementExpression) || inc2.IsKind(SyntaxKind.PostDecrementExpression))) return MakeSite("plain-assign", file, line, field.Name);
		return MakeSite("plain-read", file, line, field.Name);
	}

	private static Site MakeSite(string category, string file, int line, string note)
	{
		return new Site { Category = category, File = file, Line = line, Note = note };
	}

	private static Site StructMutation(ExpressionSyntax access, MemberAccessExpressionSyntax sub, IFieldSymbol field, AssignmentExpressionSyntax assign, StatementSyntax stmt, string file, int line)
	{
		var receiver = access is MemberAccessExpressionSyntax ma ? RecvText(ma.Expression) : "this";
		var member = sub.Name.Identifier.ValueText;
		string op;
		string rhs;
		if (assign != null)
		{
			op = assign.OperatorToken.ValueText;
			rhs = assign.Right.ToString();
		}
		else
		{
			var pu = sub.Parent;
			op = pu.IsKind(SyntaxKind.PreIncrementExpression) || pu.IsKind(SyntaxKind.PostIncrementExpression) ? "++" : "--";
			rhs = null;
		}
		var stmtNode = stmt;
		var lineStart = stmtNode.SpanStart;
		var text = stmtNode.SyntaxTree.GetText().ToString();
		string indent = Indent(text, lineStart);
		List<string> lines;
		if (assign != null && assign.IsKind(SyntaxKind.SimpleAssignmentExpression))
		{
			// Plain '=': the original evaluates the receiver, then the right-hand side, then stores into the field. So the
			// field is read after the right-hand side, and the same order is kept here.
			lines = new List<string>
			{
				"{",
				indent + "\tvar __rw_e = " + receiver + ";",
				indent + "\tvar __rw_v = " + rhs + ";",
				indent + "\tvar __rw_p = __rw_e." + field.Name + ";",
				indent + "\t__rw_p." + member + " = __rw_v;",
				indent + "\t__rw_e." + field.Name + " = __rw_p;",
				indent + "}",
			};
		}
		else
		{
			// Compound or ++/--: the original reads the member before the right-hand side, which must be pure (checked).
			lines = new List<string>
			{
				"{",
				indent + "\tvar __rw_e = " + receiver + ";",
				indent + "\tvar __rw_p = __rw_e." + field.Name + ";",
				indent + "\t__rw_p." + member + (rhs == null ? op + ";" : " " + op + " " + rhs + ";"),
				indent + "\t__rw_e." + field.Name + " = __rw_p;",
				indent + "}",
			};
		}
		return new Site
		{
			Category = "struct-mutate",
			File = file,
			Line = line,
			Note = receiver + "." + field.Name + "." + member + " " + op + (rhs != null ? " " + rhs : ""),
			StmtStart = stmtNode.SpanStart,
			StmtLength = stmtNode.Span.Length,
			Replacement = string.Join("\n", lines),
		};
	}

	// A receiver that evaluates the same way twice: names, this, member and element access over those.
	private static bool PureReceiver(ExpressionSyntax e)
	{
		if (e is MemberAccessExpressionSyntax ma) return PureReceiver(ma.Expression) || ma.Expression is IdentifierNameSyntax;
		if (e is ElementAccessExpressionSyntax ea) return PureReceiver(ea.Expression) && ea.ArgumentList.Arguments.All(a => Pure(a.Expression));
		if (e is ThisExpressionSyntax || e is BaseExpressionSyntax || e is IdentifierNameSyntax || e is LiteralExpressionSyntax) return true;
		return false;
	}

	// Calls that cannot write an entity field: RNG draws, pure math and helpers, and instance reads verified by body
	// (Entity.DirectionTo and DirectionFrom only read Center). Anything else is treated as impure.
	private static readonly string[] PureCallPrefixes =
	{
		"Main.rand.", "Math.", "MathF.", "MathHelper.", "Utils.", "Vector2.",
	};

	// Instance helpers verified by body (Entity.cs:205 and below): they read Center and write nothing.
	private static readonly string[] PureCallNames = { "DirectionTo", "DirectionFrom" };

	private static bool PureCall(InvocationExpressionSyntax inv)
	{
		var text = inv.Expression.ToString();
		return PureCallPrefixes.Any(p => text.StartsWith(p)) || PureCallNames.Contains(text);
	}

	// The receiver as the rewritten code spells it. `base` is the same object as `this`.
	private static string RecvText(ExpressionSyntax e)
	{
		return e is BaseExpressionSyntax ? "this" : e.ToString();
	}

	private static bool Pure(ExpressionSyntax e)
	{
		foreach (var n in e.DescendantNodesAndSelf())
		{
			if (n is InvocationExpressionSyntax inv && PureCall(inv)) continue;
			if (n is ObjectCreationExpressionSyntax vec && vec.Type.ToString() == "Vector2") continue;
			if (n is InvocationExpressionSyntax || n is AssignmentExpressionSyntax || n is ObjectCreationExpressionSyntax) return false;
			if (n is PrefixUnaryExpressionSyntax p && (p.IsKind(SyntaxKind.PreIncrementExpression) || p.IsKind(SyntaxKind.PreDecrementExpression))) return false;
			if (n is PostfixUnaryExpressionSyntax q && (q.IsKind(SyntaxKind.PostIncrementExpression) || q.IsKind(SyntaxKind.PostDecrementExpression))) return false;
		}
		return true;
	}
}
