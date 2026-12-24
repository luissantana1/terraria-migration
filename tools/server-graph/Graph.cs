// Plan 75 (step 15b): the C# the linked host can still reach (tick, files, startup, bridges), without what has a Rust version. Run through run.sh.
// Stops at network, UI, drawing, sound and world generation. Virtual calls count every override, so the numbers are upper bounds.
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

  string Cls(ISymbol s)=>s.ContainingType?.ToDisplayString()??"";
  var skipB=new HashSet<string>{"TileGridBridge","SimHost","Oracle","InputRaw","CensusCounter","NpcCensus","HostTransport","LinkedLocal","SaveGuard","HitFeed","PopupFeed","BestiaryDump","LightRecorder","LaboratoryGuard","ItemCensus","ProjectileCensus"};
  bool PD(SyntaxNode n)=>n!=null&&System.Text.RegularExpressions.Regex.Matches(n.ToString(),@"PortDiag\.(\w+)").Any(x=>!skipB.Contains(x.Groups[1].Value));
  bool Hook(SyntaxNode d){ var b=(d as BaseMethodDeclarationSyntax)?.Body; var e=(d as BaseMethodDeclarationSyntax)?.ExpressionBody; if(e!=null) return PD(e);
    if(b==null) return false; if(b.ToString().Contains("PortDiag.Rust.")) return true;
    foreach(var st in b.Statements.Take(6)){ if(st is ReturnStatementSyntax r&&PD(r)) return true; if(st is IfStatementSyntax f&&PD(f.Condition)&&(f.Statement.DescendantNodesAndSelf().OfType<ReturnStatementSyntax>().Any())) return true;
      if(st is IfStatementSyntax g&&PD(g.Condition)&&g.Condition.ToString().StartsWith("!")&&Lines(g)*10>Lines(d)*7) return true; } return false; }
  bool Managed(SyntaxNode n){ for(var p=n.Parent;p!=null&&!(p is MemberDeclarationSyntax);p=p.Parent) if(p is IfStatementSyntax f&&f.Condition.ToString().TrimStart().StartsWith("!")&&f.Condition.ToString().Contains("PortDiag.")&&f.Statement.Span.Contains(n.Span)) return true; return false; }
  IEnumerable<ISymbol> Refs2(SyntaxNode body){ var m=M(body.SyntaxTree); foreach(var n in body.DescendantNodes()){ ISymbol s=null;
    if(n is IdentifierNameSyntax||n is GenericNameSyntax||n is BaseObjectCreationExpressionSyntax||n is ConstructorInitializerSyntax||n is ElementAccessExpressionSyntax) s=m.GetSymbolInfo(n).Symbol; else continue;
    if(s==null||Managed(n)) continue; if(s is IMethodSymbol ms) yield return (ms.ReducedFrom??ms).OriginalDefinition; else if(s is IPropertySymbol ps) yield return ps.OriginalDefinition; } }
  bool Probe(string c)=>System.Text.RegularExpressions.Regex.IsMatch(c,"Oracle|Probe|Census|Sweep|Diff|Dump|Recorder|Battery|Fixture|WorldGenBridge|InputRaw");
  bool Stop(ISymbol s){ var c=Cls(s); var n=s.Name; return c=="Terraria.NetMessage"||c=="Terraria.MessageBuffer"||c=="Terraria.Netplay"||c=="Terraria.RemoteClient"||c=="Terraria.RemoteServer"||c.StartsWith("Terraria.Net.")||c.StartsWith("Terraria.UI")||c.StartsWith("Terraria.GameContent.UI")||c.StartsWith("Terraria.GameContent.NetModules")||c.StartsWith("Terraria.Audio")||c=="Terraria.Dust"||c=="Terraria.Gore"||c.StartsWith("Terraria.Localization")||c.StartsWith("Terraria.Social")||c.StartsWith("Terraria.Graphics")||c.StartsWith("Terraria.GameContent.Drawing")||c.StartsWith("Terraria.GameContent.Skies")||c.StartsWith("Terraria.GameContent.Shaders")||c=="Terraria.Lang"||c=="Terraria.PopupText"||c=="Terraria.CombatText"||c=="Terraria.Lighting"||c.StartsWith("Terraria.Map")||c.StartsWith("Terraria.GameContent.TextureAssets")||c.StartsWith("Terraria.WorldBuilding")||c.StartsWith("Terraria.GameContent.Biomes")||c.StartsWith("Terraria.GameContent.Generation")||c.StartsWith("Terraria.Testing")||c.StartsWith("ReLogic")||c.StartsWith("Terraria.GameInput")||(c=="Terraria.Main"&&(n.StartsWith("Draw")||n.StartsWith("GUI")||n.StartsWith("DoDraw")||n.StartsWith("LoadContent")||n=="DoUpdate_HandleInput"))||(c=="Terraria.WorldGen"&&(n=="GenerateWorld"||n=="AddPasses"||n=="AddGenPasses"||n=="CreateNewWorld"))||n.StartsWith("Draw"); }
  var seen=new Dictionary<ISymbol,string>(SymbolEqualityComparer.Default); var hooks=new Dictionary<string,int>(); var ext=new Dictionary<string,int>(); int pdl=0;
  var wgf=new HashSet<string>(File.ReadAllLines("wgfns.txt"));
  bool Fb(string c,string n)=>n.EndsWith("CSharp")||((c=="Terraria.NPC"||c=="Terraria.Projectile")&&(n.StartsWith("AI_")||n=="FindFrame"||n=="KillK23Presentation"||n=="HandleMovement"))||(c=="Terraria.Main"&&(n.StartsWith("AnimateTiles")||n.StartsWith("UpdateAudio")))||n=="TileInteractionsMouseOver"||c.EndsWith("UILinksInitializer");
  void Walk(IEnumerable<ISymbol> roots,string pass){ var q=new Queue<ISymbol>(roots); int n=0,L=0;
   while(q.Count>0){ var s=q.Dequeue(); if(seen.ContainsKey(s))continue; if(impl.TryGetValue(s,out var im)) foreach(var i in im) q.Enqueue(i);
    if(!decl.TryGetValue(s,out var d))continue; var c=Cls(s);
    if(c.StartsWith("Terraria.PortDiag")){ if(Probe(c)||(pass!="bridges"&&!c.EndsWith("SimHost")&&!c.EndsWith("ProfileActions")))continue; seen[s]="PD"; pdl+=Lines(d); foreach(var r in Refs2(d)) q.Enqueue(r); continue; }
    if(Stop(s)){ var k=c; ext[k]=ext.GetValueOrDefault(k)+1; continue; }
    if(Hook(d)||Fb(c,s.Name)){ hooks[c+"."+s.Name]=Lines(d); seen[s]="HOOK"; continue; }
    if(!c.StartsWith("Terraria.PortDiag")&&wgf.Contains(s.Name.Replace("_","").ToLowerInvariant())&&(c=="Terraria.WorldGen"||c=="Terraria.Liquid"||c=="Terraria.Framing"||c=="Terraria.Chest"||c=="Terraria.Tile"||c=="Terraria.TileObject"||c=="Terraria.Collision"||c=="Terraria.ObjectData.TileObjectData")&&s is IMethodSymbol){ seen[s]="WG:"+pass; foreach(var r in Refs2(d)) q.Enqueue(r); continue; }
    seen[s]=pass; int l=Lines(d); if(s is IPropertySymbol&&l<4)l=1; n++; L+=l; foreach(var r in Refs2(d)) q.Enqueue(r); }
   Console.WriteLine($"{pass}\t{n}\t{L}"); }
  IEnumerable<ISymbol> R(string cl,params string[] ns)=>ns.SelectMany(n=>{var x=C.GetTypeByMetadataName(cl).GetMembers(n); if(x.Length==0)Console.WriteLine("MISSING "+cl+"."+n); return x;}).Where(x=>x is IMethodSymbol);
  Walk(R("Terraria.Main","DoUpdateInWorld","UpdateTime"),"tick");
  Walk(R("Terraria.IO.WorldFile","LoadWorld","SaveWorld").Concat(R("Terraria.Player","SavePlayer","LoadPlayer")).Concat(R("Terraria.WorldGen","playWorld","serverLoadWorld","saveAndPlay")),"files");
  Walk(R("Terraria.Main","DedServ","Initialize","DoUpdate","startDedInput"),"startup+server");
  Walk(decl.Keys.Where(k=>Cls(k).StartsWith("Terraria.PortDiag")&&!Probe(Cls(k))),"bridges");
  Console.WriteLine("bridge lines "+pdl); 
  using(var f=new StreamWriter("methods.tsv")) foreach(var kv in seen.Where(k=>k.Value!="HOOK"&&k.Value!="PD")){ var d=decl[kv.Key]; f.WriteLine($"{Lines(d)}\t{Cls(kv.Key)}.{kv.Key.Name}\t{kv.Value}\t{Path.GetFileName(d.SyntaxTree.FilePath)}"); }
  File.WriteAllLines("hooks.txt",hooks.OrderByDescending(x=>x.Value).Select(x=>x.Value+"\t"+x.Key)); File.WriteAllLines("ext.txt",ext.OrderByDescending(x=>x.Value).Select(x=>x.Value+" "+x.Key));
 } }
