// Our own mod of what windows at tiles need: a desk that keeps an item and says so in its window, rests whose classes are found by reflection and drawn as rings,
// a window of which there is one that puts itself into a list, letters of its own, a cut out part, and the wheel.
using System; using System.Collections.Generic; using System.Linq; using System.Reflection; using Microsoft.Xna.Framework; using Microsoft.Xna.Framework.Graphics; using ReLogic.Graphics; using Terraria; using Terraria.DataStructures; using Terraria.GameContent; using Terraria.GameInput; using Terraria.ID; using Terraria.Localization; using Terraria.ModLoader; using Terraria.ModLoader.IO; using Terraria.ObjectData; using Terraria.UI; using Terraria.UI.Chat;

namespace TableTest { public class TableTest : Mod { } }
namespace TableTest.Things
{
	public class Desk : ModItem { public override void SetDefaults() { Item.DefaultToPlaceableTile(ModContent.TileType<DeskTile>()); } }
	/// A part for the open desk: a use puts it in and takes one, but only when none is in it yet.
	public class DeskLamp : ModItem
	{
		public override string Texture => "TableTest/Things/Desk";
		public override void SetDefaults() { Item.width = 20; Item.height = 20; Item.maxStack = 99; Item.consumable = true; Item.useStyle = 1; Item.useAnimation = (Item.useTime = 15); }
		public override bool? UseItem(Player player) => true;
		public override bool ConsumeItem(Player player) { if (DeskWindow.Open < 0 || !TileEntity.ByID.TryGetValue(DeskWindow.Open, out var e) || e is not DeskEntity d || d.Lit) return false; d.Lit = true; return true; }
		public override void OnConsumeItem(Player player) { player.AddBuff(BuffID.Shine, 600); }
	}
	public class DeskTile : ModTile
	{
		public override void SetStaticDefaults()
		{
			Main.tileFrameImportant[Type] = true; Main.tileNoAttach[Type] = true; TileObjectData.newTile.CopyFrom(TileObjectData.Style3x2); TileObjectData.newTile.HookPostPlaceMyPlayer = new PlacementHook(ModContent.GetInstance<DeskEntity>().Hook_AfterPlacement, -1, 0, false); TileObjectData.addTile(Type); AddMapEntry(new Color(120, 80, 40));
		}
		public static DeskEntity At(int i, int j) { Tile t = Main.tile[i, j]; int x = i - t.TileFrameX % 54 / 18, y = j - t.TileFrameY % 36 / 18; return TileEntity.ByPosition.TryGetValue(new Point16(x, y), out var e) && e is DeskEntity d ? d : null; }
		public override bool RightClick(int i, int j) { DeskEntity d = At(i, j); if (d == null) return false; DeskWindow.Open = d.ID; Main.playerInventory = true; Main.LocalPlayer.GetModPlayer<Resting>().Rest("Hard", 600, "RestHard"); return true; }
		public override void KillMultiTile(int i, int j, int frameX, int frameY) { ModContent.GetInstance<DeskEntity>().Kill(i, j); }
	}
	public class DeskEntity : ModTileEntity
	{
		public Item Held = new Item(); public int Turns; public bool Lit;
		public override bool IsTileValidForEntity(int x, int y) { Tile t = Main.tile[x, y]; int style = 0, alternate = 0; TileObjectData.GetTileInfo(t, ref style, ref alternate); TileObjectData data = TileObjectData.GetTileData(t.TileType, style, alternate); int one = 16 + data.CoordinatePadding; return t.HasTile && t.TileType == ModContent.TileType<DeskTile>() && t.TileFrameX / one % data.Width == 0 && t.TileFrameY / one % data.Height == 0; }
		public override int Hook_AfterPlacement(int i, int j, int type, int style, int direction, int alternate) => Place(i - 1, j - 1);
		public override void Update() { Turns++; }
		public override void OnKill() { if (!Held.IsAir) Item.NewItem(new EntitySource_TileBreak(Position.X, Position.Y), Position.X * 16, Position.Y * 16, 32, 32, Held.type, Held.stack); }
		public override void SaveData(TagCompound tag) { tag["held"] = ItemIO.Save(Held); tag["lit"] = Lit; tag.Add("turns", Turns); }
		public override void LoadData(TagCompound tag) { Held = ItemIO.Load(tag.GetCompound("held")); Lit = tag.GetBool("lit"); Turns = tag.GetInt("turns"); }
	}
	/// A rest: what is made of a class that is only known by its name.
	public abstract class Rest : ModType
	{
		public RestInstance instance; public static string ID => null; public virtual bool Shown => true; public virtual string Texture => "TableTest/Things/Rest"; public virtual LocalizedText Said => LocalizedText.Empty; public virtual Color From => Color.Gray;
		protected sealed override void Register() { ModTypeLookup<Rest>.Register(this); }
		public virtual void Draw(SpriteBatch b, Vector2 at) { b.Draw(ModContent.Request<Texture2D>(Texture).Value, at, null, From, 0f, Vector2.Zero, 1f, SpriteEffects.None, 0f); }
	}
	public class Short : Rest { public new static string ID => "Short"; public override LocalizedText Said => Language.GetText("Mods.TableTest.Rests.Short"); }
	public class Hard : Rest { readonly string look = ""; public new static string ID => "Hard"; public Hard() { } public Hard(string look) { this.look = look; } public override string Texture => "TableTest/Things/" + look; public override LocalizedText Said => Language.GetText("Mods.TableTest.Rests.Hard"); public override Color From => Color.Cyan; }
	public class RestKind { public readonly string ID; public readonly ushort Net; internal RestKind(string id, ushort n) { ID = id; Net = n; } }
	public class RestKind<T> : RestKind where T : Rest { internal RestKind(string id, ushort n) : base(id, n) { } }
	public class RestInstance
	{
		public int left, all; public Rest rest; public RestInstance(RestKind k, int time, params object[] with) { left = all = time; Type t = k.GetType().GenericTypeArguments[0]; rest = Activator.CreateInstance(t, with) as Rest; rest.instance = this; }
	}
	public class Rests : ModSystem
	{
		public static RestKind[] kinds = new RestKind[4]; static ushort next; static Dictionary<string, ushort> names = new();
		public override void ResizeArrays() { IEnumerable<Rest> all = ModContent.GetContent<Rest>(); Array.Resize(ref kinds, all.Count()); MethodInfo m = typeof(Rests).GetMethod("Register", BindingFlags.Static | BindingFlags.Public); foreach (Rest r in all) { Type t = r.GetType(); string id = (string)t.GetProperty("ID").GetValue(null); if (id == null) id = r.FullName; m.MakeGenericMethod(t).Invoke(null, new object[1] { id }); } }
		public static RestKind<T> Register<T>(string id) where T : Rest { RestKind<T> k = new RestKind<T>(id, next); names[k.ID] = k.Net; kinds[k.Net] = k; next++; return k; }
		public static RestKind Get(string id) => names.TryGetValue(id, out ushort n) ? kinds[n] : null;
	}
	public class Resting : ModPlayer
	{
		public Dictionary<string, RestInstance> rests = new();
		public RestInstance Rest(string id, int time, params object[] with) { RestInstance r = new RestInstance(Rests.Get(id), time, with); rests[id] = r; return r; }
		public override void PostUpdate() { List<string> gone = new(); foreach (var r in rests) { r.Value.left--; if (r.Value.left < 0) gone.Add(r.Key); } foreach (string id in gone) rests.Remove(id); }
	}
	/// Of these there is one of each, and they put themselves into a list.
	public abstract class Popup : ModType { public bool Active; public int Age; protected sealed override void Register() { ModTypeLookup<Popup>.Register(this); Popups.all.Add(this); } public virtual string Says => ""; public void Update() { if (Active) Age++; } }
	public class Hello : Popup { public override string Says => "Hello " + Age.ToString("D3"); } public class Never : Popup { }
	public class Popups : ModSystem { internal static readonly List<Popup> all = new List<Popup>(); public static void Flip(Type t) { if (all.Any(p => p.GetType() == t)) all.First(p => p.GetType() == t).Active ^= true; } }
	public static class DeskWindow
	{
		public static int Open = -1; static float down; static readonly Func<bool> always = () => true; static Func<bool> Wide = null;
		public static Rectangle Slot => new Rectangle(300, 300, 40, 40);
		public static void Draw(SpriteBatch b)
		{
			if (!TileEntity.ByID.TryGetValue(Open, out var e) || !(e is DeskEntity desk)) { Open = -1; return; }
			Rectangle mouse = Utils.CenteredRectangle(Main.MouseScreen, Vector2.One * 2f); Utils.DrawInvBG(b, new Rectangle(280, 280, 300, 200), Color.Navy); down += PlayerInput.ScrollWheelDeltaForUI * 0.1f;
			if (!desk.Held.IsAir) { b.Draw(TextureAssets.MagicPixel.Value, Slot, Color.White * 0.2f); ChatManager.DrawColorCodedStringWithShadow(b, FontAssets.ItemStack.Value, desk.Held.stack.ToString("N0"), new Vector2(304, 324), Color.White, 0f, Vector2.Zero, new Vector2(0.8f)); }
			if (Slot.Intersects(mouse))
			{
				Main.LocalPlayer.mouseInterface = Main.blockMouse = true; if (!desk.Held.IsAir) Main.HoverItem = desk.Held; else Main.hoverItemName = "Nothing";
				if (Main.mouseLeft && Main.mouseLeftRelease) { Swap(ref Main.mouseItem, ref desk.Held); desk.Lit = !desk.Held.IsAir; Main.mouseLeftRelease = false; }
			}
			(float low, float high) = Span(desk.Turns); float most; (_, most) = Span(1); low = Math.Min(low, most); foreach (float f in Halves(3)) low = Math.Min(low, f + 0.5f); string text = "Turns " + (desk.Turns > 5 ? "many" : "few") + $" {low:F1} {high:F1} " + ModContent.GetInstance<Hello>().Active; b.DrawString(FontAssets.MouseText.Value, text, new Vector2(300, 350), Color.White, 0f, Vector2.Zero, 1f, SpriteEffects.None, 0f);
			b.End(); RasterizerState cut = Main.Rasterizer; cut.ScissorTestEnable = true; b.Begin(SpriteSortMode.Deferred, BlendState.AlphaBlend, SamplerState.LinearClamp, DepthStencilState.None, cut, null, Matrix.Identity); b.GraphicsDevice.ScissorRectangle = new Rectangle(300, 400, 100, 40);
			string[] lines = Utils.WordwrapString(ItemLoader.GetItem(ModContent.ItemType<Desk>()).GetLocalization("Content").Value, FontAssets.MouseText.Value, 90, 5, out int last); if (always() && (Wide ?? always)()) for (int i = 0; i <= last; i++) if (!string.IsNullOrEmpty(lines[i])) Utils.DrawBorderStringFourWay(b, FontAssets.MouseText.Value, lines[i][0] + lines[i].Substring(1), 300, 400 + i * 28 + down, Color.White, Color.Black, Vector2.Zero, 1f);
		}
		static IEnumerable<float> Halves(int n) { for (int i = 0; ; i++) { if (i == n) yield break; yield return i * 0.5f; } } static (float, float) Span(int n) => (n > 0 ? 0.5f : 0f, 2f);
		static void Swap(ref Item a, ref Item b) { Item was = a.Clone(); a = b.Clone(); b = was; }
	}
	/// Something in the world that is told by functions what it does: one of its maker's, one with a variable of his, and one that is a method.
	public class Ward { public Func<bool> Over = () => false; public Action<Ward> Shows; public Func<Ward, int, bool> Ends = (w, n) => true; public Vector2 at; public int age; }
	public class Wards : ModSystem
	{
		public static List<Ward> all = new();
		public override void PreUpdateEntities() { for (int i = 0; i < all.Count; i++) { Ward w = all[i]; w.age++; if (w.Over()) { if (w.Ends(w, 3)) { all.Remove(w); i--; } } } }
		public override void PostDrawTiles() { foreach (Ward w in all) if (w.Shows != null) w.Shows(w); }
	}
	public class Warding : ModPlayer
	{
		public int left; public override void PostUpdate() { if (left > 0) left--; if (DeskWindow.Open >= 0 && Wards.all.Count == 0 && left == 0) { left = 40; float wide = 3f; Wards.all.Add(new Ward { at = Player.Center, Over = () => left < 20, Shows = Show, Ends = (w, n) => { w.age += n; return w.age * wide > 150f; } }); } }
		void Show(Ward w) { Main.spriteBatch.Draw(TextureAssets.MagicPixel.Value, w.at - Main.screenPosition, new Rectangle(0, 0, 1, 1), Color.Red, 0f, Vector2.Zero, new Vector2(left, 4f), SpriteEffects.None, 0f); }
	}
	public class Layers : ModSystem
	{
		public override void ModifyInterfaceLayers(List<GameInterfaceLayer> layers)
		{
			int n = layers.FindIndex(l => l.Name == "Vanilla: Mouse Text"); if (n == -1) return;
			layers.Insert(n, new LegacyGameInterfaceLayer("Desk", delegate { DeskWindow.Draw(Main.spriteBatch); return true; }, InterfaceScaleType.UI));
			layers.Insert(n, new LegacyGameInterfaceLayer("Rests", delegate { float x = 20f; foreach (RestInstance r in Main.LocalPlayer.GetModPlayer<Resting>().rests.Values) if (r.rest.Shown) { r.rest.Draw(Main.spriteBatch, new Vector2(x, 20f)); Utils.DrawBorderString(Main.spriteBatch, r.rest.Said.Value + " " + r.left, new Vector2(x, 60f), Color.White); x += 50f; } return true; }, InterfaceScaleType.UI));
			layers.Insert(n, new LegacyGameInterfaceLayer("Popups", delegate { if (DeskWindow.Open >= 0 && !ModContent.GetInstance<Hello>().Active) Popups.Flip(typeof(Hello)); foreach (Popup p in Popups.all) { p.Update(); if (p.Active) Utils.DrawBorderString(Main.spriteBatch, p.Says, new Vector2(20f, 90f), Color.White); } return true; }, InterfaceScaleType.UI));
		}
	}
}
