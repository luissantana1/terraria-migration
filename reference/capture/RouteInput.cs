// Routes vanilla's XNA input reads to Terraria.PortDiag.InputRaw (InputRaw.cs) in the SCRATCH copy of pristine/ that tools/build-vanilla-capture.sh
// compiles, so a script can hold the keyboard and the mouse. Every Keyboard.GetState, Mouse.GetState and GamePad.GetState in PlayerInput.cs (6), and the
// ones in Main.GetInputText and Main.DoUpdate_HandleInput (1 each). Refuses to write when a count differs.
//   route-input <refs.rsp>      (the .cs files the rsp names are parsed; the two files are rewritten in place)
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.CSharp.Syntax;

internal static class RouteInput
{
	private static int Main(string[] args)
	{
		var trees = File.ReadAllLines(args[0]).Where(l => l.EndsWith("/Terraria/GameInput/PlayerInput.cs") || l.EndsWith("/Terraria/Main.cs"))
			.Select(f => CSharpSyntaxTree.ParseText(File.ReadAllText(f), new CSharpParseOptions(LanguageVersion.Latest), f)).ToList();
		return RewriteInputRaw(trees, true);
	}
	private static string Rel(string path) => path;

	private static int RewriteInputRaw(List<SyntaxTree> trees, bool apply)
	{
		// Each file lists its methods (null: the whole file) with the expected number of XNA reads. Several methods of one
		// file are collected first and replaced in one pass (plan 71, 9b2: Main.cs GetInputText and DoUpdate_HandleInput).
		var targets = new (string Suffix, string Method, int Expected)[]
		{
			("/Terraria/GameInput/PlayerInput.cs", null, 6),
			("/Terraria/Main.cs", "GetInputText", 1),
			("/Terraria/Main.cs", "DoUpdate_HandleInput", 1),
		};
		int hooks = 0, files = 0;
		foreach (var suffix in targets.Select(t => t.Suffix).Distinct())
		{
			var tree = trees.SingleOrDefault(t => t.FilePath.Replace('\\', '/').EndsWith(suffix));
			if (tree == null) { Console.Error.WriteLine("input-raw: expected exactly one " + suffix + "; nothing written"); return 4; }
			var root = tree.GetRoot();
			var allSites = new List<MemberAccessExpressionSyntax>();
			var labels = new List<string>();
			foreach (var (_, methodName, expected) in targets.Where(t => t.Suffix == suffix))
			{
				SyntaxNode scope = root;
				if (methodName != null)
				{
					var found = root.DescendantNodes().OfType<MethodDeclarationSyntax>().Where(m => m.Identifier.ValueText == methodName).ToList();
					if (found.Count == 0) { Console.WriteLine("  " + Rel(tree.FilePath) + " " + methodName + " not present in this tree (no hook)"); continue; }
					if (found.Count != 1) { Console.Error.WriteLine("input-raw: " + methodName + " is not unique in " + suffix + "; nothing written"); return 4; }
					scope = found[0];
				}
				var sites = scope.DescendantNodes().OfType<MemberAccessExpressionSyntax>().Where(IsXnaInputRead).ToList();
				if (sites.Count == 0 && scope.ToString().Split(new[] { "global::Terraria.PortDiag.InputRaw." }, StringSplitOptions.None).Length - 1 == expected)
				{
					// Already applied (a second run): the hooks are present and no plain read is left. Nothing to do.
					Console.WriteLine("  " + Rel(tree.FilePath) + (methodName == null ? "" : " " + methodName) + " hooks already present: " + expected);
					continue;
				}
				if (sites.Count != expected)
				{
					Console.Error.WriteLine("input-raw: expected " + expected + " XNA read(s) in " + suffix + (methodName == null ? "" : " " + methodName) + ", found " + sites.Count + "; nothing written");
					return 4;
				}
				allSites.AddRange(sites);
				labels.Add(methodName ?? "(file)");
			}
			if (allSites.Count == 0) continue;
			var newRoot = root.ReplaceNodes(allSites, (orig, _) =>
				SyntaxFactory.ParseExpression(InputRawName(orig)).WithTriviaFrom(orig));
			Console.WriteLine("  " + Rel(tree.FilePath) + " " + string.Join(", ", labels) + " hooks: " + allSites.Count);
			if (apply) File.WriteAllText(tree.FilePath, newRoot.ToFullString());
			hooks += allSites.Count;
			files++;
		}
		Console.WriteLine("input-raw " + (apply ? "applied" : "would apply") + ": " + hooks + " hook(s) in " + files + " file(s)" + (hooks == 0 ? " (already present)" : ""));
		return 0;
	}

	private static bool IsXnaInputRead(MemberAccessExpressionSyntax m)
	{
		if (!(m.Expression is IdentifierNameSyntax owner) || !(m.Name is IdentifierNameSyntax call)) return false;
		if (call.Identifier.ValueText != "GetState") return false;
		var type = owner.Identifier.ValueText;
		return type == "Keyboard" || type == "Mouse" || type == "GamePad";
	}

	private static string InputRawName(MemberAccessExpressionSyntax m)
	{
		switch (((IdentifierNameSyntax)m.Expression).Identifier.ValueText)
		{
			case "Keyboard": return "global::Terraria.PortDiag.InputRaw.KeyboardGetState";
			case "Mouse": return "global::Terraria.PortDiag.InputRaw.MouseGetState";
			default: return "global::Terraria.PortDiag.InputRaw.GamePadGetState";
		}
	}
}
