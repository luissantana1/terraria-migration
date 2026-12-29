// A mod whose whole program is run (`src/Whole.cs`), because it is built on a library that the translator has written itself (`kit/`): a window that a key
// opens, what a click does, what is kept with the character, and in `Load` a little of everything that C# can do; what goes wrong there is a mistake.
using System; using System.Collections.Generic; using System.Linq; using Terraria; using Terraria.GameInput; using Terraria.Localization; using Terraria.ModLoader; using Terraria.ModLoader.IO;
using SilkyUIFramework.Attributes; using SilkyUIFramework.Elements; using SilkyUIFramework.Extensions;
namespace WindowTest;
public class WindowTest : Mod
{
	class E { public string Name; public int P; public E(string n, int p) { Name = n; P = p; } }
	static void Is(string what, object a, object b) { if (a.ToString() != b.ToString()) throw new Exception(what + " is " + a + " and not " + b); }
	public override void Load() {
	var d = new Dictionary<string,int>(); for (int i = 0; i < 40; i++) d.TryAdd("k" + i, i); Is("dict", d.Count, 40); Is("get", d["k33"], 33); d.Remove("k5"); Is("gone", d.ContainsKey("k5"), false); Is("dict sum", d.Values.Sum(), 775);
	var l = new List<E>(); l.Add(new E("a", 1)); l.Add(new E("b", 3)); l.Add(new E("c", 3)); l.Add(new E("d", 2)); var o = l.OrderByDescending(x => x.P).ToList(); Is("order", string.Join(",", o.Select(x => x.Name)), "b,c,d,a"); Is("count", o.Count, 4);
	Is("where", l.Where(x => x.P > 1).Count(), 3); Is("last", l.FindLastIndex(x => x.P == 3), 2); l.Insert(1, new E("z", 9)); Is("insert", l[1].Name + l[2].Name + l.Count, "zb5");
	bool first = true; var v = new List<E>(); v.AddRange(l.Where((E e) => { if (e.P == 3 && !first) return false; first = false; return true; })); Is("closure", v.Count, 3);
	float f = 1.5f; Is("float", f * 2, "3"); Is("div", 7 / 2 + 7 % 4, 6); Is("clamp", Math.Clamp(-1f, -0.25f, 0f), "-0.25"); Is("double", 0.1 + 0.2, "0.30000000000000004"); Is("format", 1234.5.ToString("N2"), "1,234.50"); Is("interp", $"{f:0.00}|{l.Count}", "1.50|5");
	int? q = null; Is("null", q ?? 4, 4); q = 3; Is("has", q.Value + 1, 4); Is("switch", Sw("b") + Sw("zz"), 1); try { throw new InvalidOperationException("x"); } catch (Exception e) { Is("caught", e.Message, "x"); } finally { Is("finally", 1, 1); }
	Is("sort", string.Join("", new[]{3,1,2}.OrderBy(x => x)), "123"); var t = (1, "x"); Is("tuple", t.Item2, "x"); Is("eq", "ab".Substring(1).Equals((object)"b"), true); Is("empty", string.Empty + "x", "x"); Is("uint", (uint)3 - 1u, 2);
	}
	static int Sw(string s) => s switch { "a" => 1, "b" => 2, "c" => 3, "d" => 4, "e" => 5, "f" => 6, "g" => 7, "h" => 8, _ => -1 };
}
public class Counter : ModPlayer
{
	public static ModKeybind Opens; public int Pressed; public string Word = "none";
	public override void Load() => Opens = KeybindLoader.RegisterKeybind(Mod, "Opens", "O");
	public override void ProcessTriggers(TriggersSet triggers) { if (Opens.JustPressed) Window.Shown = !Window.Shown; }
	public override void SaveData(TagCompound tag) { var all = new TagCompound(); all["pressed"] = Pressed; all["word"] = Word; tag["all"] = all; }
	public override void LoadData(TagCompound tag) { if (!tag.TryGet<TagCompound>("all", out var all)) return; Pressed = all.GetInt("pressed"); Word = all.GetString("word"); }
}
[RegisterUI("NONE", 0, InterfaceScaleType.UI)]
public class Window : BaseBody
{
	public static bool Shown; public override bool Enabled => Shown;
	protected override void OnInitialize()
	{
		SetLeft(100, 0, 0); SetTop(50, 0, 0); SetSize(300, 200, 0, 0); var text = new UITextView().Join(this); Says(text);
		LeftMouseDown += (_, _) => { var c = Main.LocalPlayer.GetModPlayer<Counter>(); c.Pressed++; c.Word = "two words"; Says(text); };
	}
	static void Says(UITextView t) => t.Text = Language.GetTextValue("Mods.WindowTest.Title", Main.LocalPlayer.GetModPlayer<Counter>().Pressed);
}
