// A mod whose windows are made of Terraria's own parts and that has nothing in the world: its whole program is run (`src/Whole.cs`, `kit/Vanilla.cs`). A key opens a
// panel with a list that scrolls, a click counts, the recipes of the game are read, and in `Load` what such mods do beside it: work that waits, marks in texts.
using System; using System.Collections.Generic; using System.Linq; using System.Threading; using System.Threading.Tasks; using Microsoft.Xna.Framework; using Microsoft.Xna.Framework.Graphics; using Terraria; using Terraria.DataStructures; using Terraria.GameContent.UI.Elements; using Terraria.GameInput; using Terraria.ID; using Terraria.Localization; using Terraria.ModLoader; using Terraria.ModLoader.IO; using Terraria.UI; using Terraria.UI.Chat;
namespace PartsTest;
public class PartsTest : Mod
{
	public static ModKeybind Opens; public static string Waited = ""; static void Is(string what, object a, object b) { if (a.ToString() != b.ToString()) throw new Exception(what + " is " + a + " and not " + b); }
	public override void Load()
	{
		Opens = KeybindLoader.RegisterKeybind(this, "Opens", "O"); ChatManager.Register<Mark>("mark"); var all = ChatManager.ParseMessage("one [mark/7:two] [no", Color.White); Is("marks", string.Join("|", all.Select(x => x.Text)), "one |<two7>| [no");
		string s = ""; for (int i = 0; i < 3; i++) try { try { throw new InvalidOperationException(i.ToString()); } catch (Exception e) when (e.Message == "1") { s += "when "; } catch (InvalidOperationException e) { s += e.Message + " "; } finally { s += "end "; } } catch (Exception) { s += "wrong"; } Is("a catch that looks", s, "0 end when end 2 end ");
		var set = new SortedSet<int> { 3, 1, 2, 3 }; Is("sorted", string.Join(",", set), "1,2,3"); _ = Work(); Is("work", Waited, "began");
	}
	static async Task Work() { Waited = "began"; await Task.Delay(100); Waited += " waited"; var stop = new CancellationTokenSource(); stop.Cancel(); try { stop.Token.ThrowIfCancellationRequested(); } catch (OperationCanceledException) when (stop.IsCancellationRequested) { Waited += " stopped"; } }
}
class Mark : ITagHandler { public TextSnippet Parse(string text, Color baseColor = default, string options = null) => new("<" + text + options + ">", baseColor); }
public class Keeps : ModPlayer
{
	public List<string> Names = new(); public override void ProcessTriggers(TriggersSet triggers) { if (PartsTest.Opens.JustPressed) Windows.Toggle(); } public override void Initialize() => Names = new();
	public override void SaveData(TagCompound tag) => tag["names"] = Names; public override void LoadData(TagCompound tag) => Names = tag.GetList<string>("names").ToList();
}
public class Windows : ModSystem
{
	static UserInterface ui; static Page page; static GameTime last; public static int Recipes; public override void Load() { ui = new(); page = new(); page.Activate(); } public static void Toggle() => ui.SetState(ui.CurrentState == null ? page : null); public override void UpdateUI(GameTime t) { last = t; if (ui.CurrentState != null) ui.Update(t); }
	public override void PostAddRecipes() { for (int i = 0; i < Recipe.numRecipes; i++) if (Main.recipe[i].createItem.type == ItemID.Torch && Main.recipe[i].requiredItem.Any(x => x.type == ItemID.Gel)) Recipes++; }
	public override void ModifyInterfaceLayers(List<GameInterfaceLayer> layers) { int at = layers.FindIndex(l => l.Name == "Vanilla: Mouse Text"); if (at >= 0) layers.Insert(at, new LegacyGameInterfaceLayer("PartsTest: page", () => { if (ui.CurrentState != null) ui.Draw(Main.spriteBatch, last); return true; }, InterfaceScaleType.UI)); }
}
class Page : UIState
{
	UIText says; public override void OnInitialize()
	{
		var panel = new UIPanel(); panel.Left.Set(100, 0); panel.Top.Set(50, 0); panel.Width.Set(300, 0); panel.Height.Set(200, 0); Append(panel); says = new UIText("Pressed 0 times"); panel.Append(says); panel.OnLeftClick += (e, on) => { var c = Main.LocalPlayer.GetModPlayer<Keeps>(); if (e.Target == panel) c.Names.Add("click " + c.Names.Count); Says(); };
		var list = new UIList(); list.Top.Set(40, 0); list.Width.Set(-25, 1); list.Height.Set(-40, 1); panel.Append(list); var bar = new UIScrollbar(); bar.Top.Set(40, 0); bar.Height.Set(-40, 1); bar.HAlign = 1; panel.Append(bar); list.SetScrollbar(bar); for (int i = 0; i < 40; i++) list.Add(new UIText("line " + i) { Height = new(20, 0) }); Says();
	}
	void Says() => says.SetText("Pressed " + Main.LocalPlayer.GetModPlayer<Keeps>().Names.Count + " times, " + Windows.Recipes + " with gel, " + PartsTest.Waited); public override void OnActivate() { if (says != null) Says(); }
}
