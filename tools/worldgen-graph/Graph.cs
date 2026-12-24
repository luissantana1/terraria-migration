// Plan 74 (step 15): what each world generation pass reaches, in methods and lines. Run through run.sh; the output is the porting checklist.
// A hooked method (PortDiag) counts as native and is not followed. Virtual calls count every override, so the numbers are upper bounds.
using System; using System.Collections.Generic; using System.IO; using System.Linq;
using Microsoft.CodeAnalysis; using Microsoft.CodeAnalysis.CSharp; using Microsoft.CodeAnalysis.CSharp.Syntax;
class G {
 static Compilation C; static Dictionary<SyntaxTree,SemanticModel> sm=new();
 static SemanticModel M(SyntaxTree t){ if(!sm.TryGetValue(t,out var m)) sm[t]=m=C.GetSemanticModel(t); return m; }
 static int Lines(SyntaxNode n){ var s=n.GetLocation().GetLineSpan(); return s.EndLinePosition.Line-s.StartLinePosition.Line+1; }
 static Dictionary<ISymbol,List<ISymbol>> impl=new(SymbolEqualityComparer.Default);
 static IEnumerable<ISymbol> Refs(SyntaxNode body){ var m=M(body.SyntaxTree);
  foreach(var n in body.DescendantNodes()){ ISymbol s=null;
   if(n is IdentifierNameSyntax||n is GenericNameSyntax||n is BaseObjectCreationExpressionSyntax||n is ConstructorInitializerSyntax||n is ElementAccessExpressionSyntax) s=m.GetSymbolInfo(n).Symbol;
   if(s is IMethodSymbol ms){ s=(ms.ReducedFrom??ms).OriginalDefinition; yield return s; }
   else if(s is IPropertySymbol ps) { yield return ps.OriginalDefinition; } } }
 static bool Hooked(SyntaxNode d)=>d.ToString().Contains("PortDiag.") && !System.Text.RegularExpressions.Regex.Replace(d.ToString(),@"PortDiag\.TileGridBridge","").Contains("PortDiag.")==false;
 static void Main(string[] a){
  var refs=new List<string>(); var src=new List<string>(); var opt=new CSharpParseOptions(LanguageVersion.Latest); 
  foreach(var l in File.ReadLines(a[0])){ var x=l.Trim(); if(x.StartsWith("-r:")) refs.Add(x.Substring(3).Trim('"')); else if(x.Length>0&&!x.StartsWith("-")) src.Add(x.Trim('"')); }
  var trees=src.AsParallel().Select(p=>CSharpSyntaxTree.ParseText(File.ReadAllText(p),opt,p)).ToList();
  C=CSharpCompilation.Create("x",trees,refs.Where(File.Exists).Distinct().Select(r=>MetadataReference.CreateFromFile(r)),new CSharpCompilationOptions(OutputKind.DynamicallyLinkedLibrary,allowUnsafe:true));
  var decl=new Dictionary<ISymbol,SyntaxNode>(SymbolEqualityComparer.Default);
  foreach(var t in trees){ var m=M(t); foreach(var d in t.GetRoot().DescendantNodes()){ if(d is BaseMethodDeclarationSyntax||d is PropertyDeclarationSyntax||d is IndexerDeclarationSyntax){ var s=m.GetDeclaredSymbol(d); if(s==null)continue; decl[s.OriginalDefinition]=d;
    ISymbol o=(s as IMethodSymbol)?.OverriddenMethod??(ISymbol)(s as IPropertySymbol)?.OverriddenProperty; while(o!=null){ var k=o.OriginalDefinition; if(!impl.TryGetValue(k,out var q))impl[k]=q=new(); q.Add(s.OriginalDefinition); o=(o as IMethodSymbol)?.OverriddenMethod??(ISymbol)(o as IPropertySymbol)?.OverriddenProperty; }
   } } }
  Console.Error.WriteLine($"trees {trees.Count} decls {decl.Count}");
  bool Hook(SyntaxNode d)=>System.Text.RegularExpressions.Regex.Matches(d.ToString(),@"PortDiag\.(\w+)").Any(x=>x.Groups[1].Value!="TileGridBridge");
  string Cls(ISymbol s)=>s.ContainingType?.ToDisplayString()??"";
  bool InGen(ISymbol s){ var c=Cls(s); return true; }
  var wg=C.GetTypeByMetadataName("Terraria.WorldGen");
  var seen=new Dictionary<ISymbol,string>(SymbolEqualityComparer.Default);
  var hooks=new HashSet<string>(); 
  // stop list: engine side the generator only touches in passing
  bool Stop(ISymbol s){ var c=Cls(s); return c.StartsWith("Terraria.PortDiag")||c=="Terraria.NetMessage"||c.StartsWith("Terraria.Net")||c.StartsWith("Terraria.UI")||c.StartsWith("Terraria.GameContent.UI")||c.StartsWith("Terraria.IO")||c.StartsWith("Terraria.Audio")||c=="Terraria.Dust"||c=="Terraria.Gore"||c=="Terraria.Player"||c=="Terraria.NPC"||c=="Terraria.Projectile"||c.StartsWith("Terraria.Localization")||c.StartsWith("Terraria.Social")||c.StartsWith("Terraria.Achievements")||c.StartsWith("Terraria.GameContent.Achievements")||c.StartsWith("Terraria.Graphics")||c=="Terraria.Item"||c=="Terraria.WorldItem"||c.StartsWith("Terraria.GameContent.Creative")||c=="Terraria.Lang"||c.StartsWith("Terraria.Map")||c.StartsWith("Terraria.GameContent.Events")||c.StartsWith("Terraria.GameContent.TextureAssets")||c=="Terraria.Main"; }
  var ext=new Dictionary<string,int>();
  (int n,int lines) Walk(IEnumerable<ISymbol> roots,string pass){ var q=new Queue<ISymbol>(roots); int n=0,L=0;
   while(q.Count>0){ var s=q.Dequeue(); if(seen.ContainsKey(s))continue; if(impl.TryGetValue(s,out var im)) foreach(var i in im) q.Enqueue(i);
    if(!decl.TryGetValue(s,out var d))continue; if(Stop(s)){ var k=Cls(s)+"."+s.Name; ext[k]=ext.GetValueOrDefault(k)+1; continue; }
    if(Hook(d)){ hooks.Add(Cls(s)+"."+s.Name); seen[s]="HOOK"; continue; }
    seen[s]=pass; int l=Lines(d); if(s is IPropertySymbol&&l<4)l=1; n++; L+=l; foreach(var r in Refs(d)) q.Enqueue(r); }
   return (n,L); }
  var ap=(MethodDeclarationSyntax)decl[wg.GetMembers("AddPasses").First()];
  int tb=0; Console.WriteLine("PASS\town\tnew methods\tnew lines");
  foreach(var inv in ap.DescendantNodes().OfType<InvocationExpressionSyntax>().Where(i=>i.Expression.ToString()=="AddGenerationPass")){
   var name=inv.ArgumentList.Arguments[0].ToString().Replace("GenPassNameID.",""); if(name.Length>40)name=name.Substring(0,40);
   int own=Lines(inv); tb+=own; var r=Walk(Refs(inv).ToList(),name); Console.WriteLine($"{name}\t{own}\t{r.n}\t{r.lines}"); }
  foreach(var root in new[]{"Reset","Finish","clearWorld","DisablePassesForSpecialSeeds","RestoreTemporaryStateChanges"}) foreach(var s in wg.GetMembers(root)){ var r=Walk(new[]{s},root); Console.WriteLine($"{root}()\t0\t{r.n}\t{r.lines}"); }
  var gen=C.GetTypeByMetadataName("Terraria.WorldBuilding.WorldGenerator"); var g=Walk(gen.GetMembers("GenerateWorld"),"runner"); Console.WriteLine($"runner\t0\t{g.n}\t{g.lines}");
  Console.WriteLine("AddPasses own "+tb);
  using var f=new StreamWriter("methods.tsv"); foreach(var kv in seen.Where(k=>k.Value!="HOOK")){ var d=decl[kv.Key]; f.WriteLine($"{Lines(d)}\t{Cls(kv.Key)}.{kv.Key.Name}\t{kv.Value}\t{Path.GetFileName(d.SyntaxTree.FilePath)}"); }
  File.WriteAllLines("hooks.txt",hooks.OrderBy(x=>x)); File.WriteAllLines("ext.txt",ext.OrderByDescending(x=>x.Value).Select(x=>x.Value+" "+x.Key));
 } }
