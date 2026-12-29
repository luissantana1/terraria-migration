// Our own windows for mods that are built on SilkyUIFramework: what such a mod names of it, written anew on the port's drawing (`G`). Not all of that
// library is here: what was needed so far. What it does not have is said in the mod's report. Blurred backgrounds and turned letters are left out.
using System; using System.Collections.Generic; using Microsoft.Xna.Framework; using Microsoft.Xna.Framework.Graphics; using ReLogic.Content; using ReLogic.Graphics; using Terraria; using Terraria.Audio; using Terraria.GameContent; using Terraria.ID; using SilkyUIFramework.Animation; using SilkyUIFramework.Elements; using SilkyUIFramework.UserInterfaces;

namespace Microsoft.Extensions.DependencyInjection
{
	public static class ServiceProviderServiceExtensions { public static T GetService<T>(IServiceProvider p) { object o = SilkyUIFramework.SilkyUISystem.Manager; if (o is T a) return a; o = SilkyUIFramework.SilkyUISystem.Menu; return o is T b ? b : default; } public static T GetRequiredService<T>(IServiceProvider p) => GetService<T>(p) is { } t ? t : throw new InvalidOperationException("nobody does this here: " + typeof(T).Name); }
}
namespace SilkyUIFramework
{
	static class Read
	{
		/// `12px 50% 3#`: the numbers by what stands behind them; a plain number is in points.
		public static void Marks(string s, out float px, out float percent, out float align) { px = percent = align = 0; foreach (string p in s.Trim().Split(' ', StringSplitOptions.RemoveEmptyEntries)) { if (p.EndsWith("px")) px = float.Parse(p.Substring(0, p.Length - 2)); else if (p.EndsWith("%")) percent = float.Parse(p.Substring(0, p.Length - 1)) / 100f; else if (p.EndsWith("#")) align = float.Parse(p.Substring(0, p.Length - 1)) / 100f; else px = float.Parse(p); } }
		public static float[] All(string s) { var l = new List<float>(); foreach (string p in s.Trim().Split(' ', StringSplitOptions.RemoveEmptyEntries)) l.Add(float.Parse(p.EndsWith("px") ? p.Substring(0, p.Length - 2) : p)); return l.ToArray(); }
	}
	public struct Anchor { public float Pixels, Percent, Alignment; public Anchor(float pixels, float percent = 0, float alignment = 0) { Pixels = pixels; Percent = percent; Alignment = alignment; } public static Anchor Parse(string s, IFormatProvider f) { Read.Marks(s, out float a, out float b, out float c); return new(a, b, c); } public float CalculatePosition(float room, float size) => Pixels + room * Percent + (room - size) * Alignment; }
	public struct Dimension { public float Pixels, Percent; public Dimension(float pixels, float percent = 0) { Pixels = pixels; Percent = percent; } public static Dimension Parse(string s, IFormatProvider f) { Read.Marks(s, out float a, out float b, out _); return new(a, b); } public float CalculateSize(float room) => Pixels + room * Percent; }
	public struct Margin { public float Left, Top, Right, Bottom; public Margin(float all) { Left = Top = Right = Bottom = all; } public Margin(float x, float y) { Left = Right = x; Top = Bottom = y; } public Margin(float l, float t, float r, float b) { Left = l; Top = t; Right = r; Bottom = b; } public static Margin Parse(string s, IFormatProvider f) { var a = Read.All(s); return a.Length switch { 1 => new(a[0]), 2 => new(a[0], a[1]), 4 => new(a[0], a[1], a[2], a[3]), _ => throw new FormatException("a margin: " + s) }; } public float Horizontal => Left + Right; public float Vertical => Top + Bottom; }
	public struct Size { public float Width, Height; public Size(float both) { Width = Height = both; } public Size(float w, float h) { Width = w; Height = h; } public static readonly Size Zero = default; public static Size Parse(string s, IFormatProvider f) { var a = Read.All(s); return a.Length > 1 ? new(a[0], a[1]) : new(a[0]); } public static implicit operator Size(Vector2 v) => new(v.X, v.Y); public static implicit operator Vector2(Size s) => new(s.Width, s.Height); }
	public struct Bounds { public float X, Y, Width, Height; public Bounds(float x, float y, float width, float height) { X = x; Y = y; Width = width; Height = height; } public float Left => X; public float Top => Y; public float Right => X + Width; public float Bottom => Y + Height; public Vector2 Position => new(X, Y); public Size Size => new(Width, Height); public Vector2 Center => new(X + Width / 2f, Y + Height / 2f); public Vector2 LeftTop => Position; public Vector2 RightBottom => new(Right, Bottom); public bool Contains(Vector2 p) => p.X >= X && p.Y >= Y && p.X < Right && p.Y < Bottom; public bool Intersects(Bounds o) => o.X < Right && X < o.Right && o.Y < Bottom && Y < o.Bottom; }
	public static class SUIColor { public static Color Border => new(18, 18, 38); public static Color Background => new(63, 65, 151); public static Color Highlight => new(233, 176, 0); public static Color Warn => new(200, 40, 40); }
	public enum MouseButtonType { Left, Middle, Right } public enum LayoutType { Flexbox, Grid, Custom } public enum HiddenBox { Outer, Middle, Inner } public enum BoxSizing { Border, Content } public enum Positioning { Relative, Absolute, Sticky, Fixed, Static } public enum FlexDirection { Row, Column } public enum MainAlignment { Start, End, Center, SpaceEvenly, SpaceBetween } public enum CrossAlignment { Start, Center, End, Stretch } public enum CrossContentAlignment { Start, Center, End, SpaceEvenly, SpaceBetween, Stretch } public enum Direction { Horizontal, Vertical }
	public class UIMouseEvent { public UIView Source { get; } public UIView Previous { get; internal set; } public Vector2 MousePosition { get; } public UIMouseEvent(UIView source, Vector2 position) { Source = Previous = source; MousePosition = position; } }
	public class UIScrollWheelEvent : UIMouseEvent { public int ScrollDelta { get; } public UIView ScrollElement { get; private set; } public UIScrollWheelEvent(UIView s, Vector2 p, int d) : base(s, p) { ScrollDelta = d; } public void LockScroll(UIView v) => ScrollElement ??= v; }
	public class SilkyUI { Matrix m = Matrix.Identity; public ref Matrix TransformMatrix => ref m; public static RasterizerState ScissorRasterizerState { get; } = new(); }
	public class SilkyUIManager { public bool TryGetInstance<TBody>(out TBody body) where TBody : BaseBody { foreach (var b in SilkyUISystem.Bodies) if (b is TBody t) { body = t; return true; } body = null; return false; } }

	/// How what a window draws comes to the game: moved, stretched and faded as a whole, and only where it may be seen.
	static class Paint
	{
		public static float Alpha = 1, X, Y, Scale = 1; static readonly List<Bounds> clips = new(); static uint C(Color c) => (Alpha < 1 ? c * Alpha : c).PackedValue; static float U(float v) => v * Scale + X; static float V(float v) => v * Scale + Y;
		public static void Whole() { Alpha = Scale = 1; X = Y = 0; clips.Clear(); on = false; }
		public static void In(Bounds b) { if (clips.Count > 0) { var o = clips[clips.Count - 1]; float x = Math.Max(o.X, b.X), y = Math.Max(o.Y, b.Y); b = new(x, y, Math.Max(0, Math.Min(o.Right, b.Right) - x), Math.Max(0, Math.Min(o.Bottom, b.Bottom) - y)); } clips.Add(b); Set(); } public static void Out() { clips.RemoveAt(clips.Count - 1); Set(); }
		static bool on; static void Set() { if (on) G.ClipEnds(); on = clips.Count > 0; if (!on) return; var b = clips[clips.Count - 1]; G.Clip(U(b.X), V(b.Y), b.Width * Scale, b.Height * Scale); }
		public static void Box(Vector2 p, Vector2 s, Vector4 r, Color c, float border, Color rim) { if (s.X > 0 && s.Y > 0 && (c != Color.Transparent || border > 0)) G.Shape(U(p.X), V(p.Y), s.X * Scale, s.Y * Scale, r.X * Scale, r.Y * Scale, r.Z * Scale, r.W * Scale, C(c), border * Scale, C(rim)); }
		public static void Text(int font, Vector2 p, float scale, string t, Color c, float border, Color rim) { if (!string.IsNullOrEmpty(t)) G.Letters(font, U(p.X), V(p.Y), scale * Scale, scale * Scale, t, C(c), border, C(rim)); } public static void Icon(Vector2 middle, float limit, float scale, Color c, int item) => G.Icon(U(middle.X), V(middle.Y), limit, scale * Scale, C(c), item); public static void Picture(string name, Vector2 p, Vector2 scale, Color c, float turn, Vector2 origin) => G.Sprite(name, U(p.X), V(p.Y), scale.X * Scale, scale.Y * Scale, C(c), turn, origin.X, origin.Y);
		/// Two bars with round ends that cross, with a border.
		public static void Cross(Vector2 p, Vector2 s, float round, Color c, float border, Color rim) => G.Cross(U(p.X), V(p.Y), s.X * Scale, round * Scale, C(c), border * Scale, C(rim));
	}

	/// All windows of the mod: once a tick what is typed and clicked, their own work, where everything lies, and the drawing.
	public class SilkyUISystem
	{
		class Services : IServiceProvider { public object GetService(Type t) => null; } public static IServiceProvider ServiceProvider { get; } = new Services(); internal static readonly SilkyUIManager Manager = new(); internal static MouseMenu Menu; internal static readonly List<BaseBody> Bodies = new(); static UIView hover, focus; static readonly UIView[] pressed = new UIView[3]; static readonly bool[] down = new bool[3];
		internal static void Begin(List<int> kinds, List<int> ranks) { foreach (var b in Bodies) b.Leaves(); Bodies.Clear(); hover = focus = null; pressed[0] = pressed[2] = null; for (int i = kinds.Count - 1; i >= 0; i--) { var b = (BaseBody)G.MakeAgain(kinds[i]); b.Rank = ranks[i]; Add(b); } Menu = new MouseMenu { Rank = int.MaxValue }; Add(Menu); }
		/// Over those of its rank, under those with a higher one.
		static void Over(BaseBody b) { Bodies.Remove(b); int i = Bodies.Count; while (i > 0 && Bodies[i - 1].Rank > b.Rank) i--; Bodies.Insert(i, b); } static void Add(BaseBody b) { b.SilkyUI = new SilkyUI(); Over(b); b.Enters(b.SilkyUI); b.Initialize(); }
		internal static bool Focused(UIView v) => focus == v; internal static void Focus(UIView v) { if (focus == v) return; var old = focus; focus = v; old?.OnLostFocus(new(old, Main.MouseScreen)); v?.OnGotFocus(new(v, Main.MouseScreen)); }
		static bool In(UIView v, UIView over) { for (; v != null; v = v.Parent) if (v == over) return true; return false; } static BaseBody BodyOf(UIView v) { while (v?.Parent != null) v = v.Parent; return v as BaseBody; }
		static void Press(int n, bool now, Vector2 at)
		{
			if (now == down[n]) return; down[n] = now; if (now) { pressed[n] = hover; if (BodyOf(hover) is { } b && b != Menu) Over(b); hover?.OnMouseDown((MouseButtonType)n, new(hover, at)); Focus(hover); return; }
			var p = pressed[n]; pressed[n] = null; if (p == null) return; p.OnMouseUp((MouseButtonType)n, new(p, at)); if (hover == p) p.OnMouseClick((MouseButtonType)n, new(p, at));
		}
		internal static void Run(GameTime time)
		{
			var at = Main.MouseScreen; var all = Bodies.ToArray(); foreach (var b in all) if (b.Enabled) b.HandleUpdate(time);
			if (focus != null && BodyOf(focus) is { } f && (!f.Enabled || !f.IsInteractable)) Focus(null); if (focus != null && BodyOf(focus) == null) focus = null;
			UIView under = null; for (int i = all.Length - 1; i >= 0 && under == null; i--) if (all[i].Enabled && all[i].IsInteractable) under = all[i].GetElementAt(at);
			if (under != hover) { var old = hover; hover = under; old?.OnMouseLeave(new(old, at)); under?.OnMouseEnter(new(under, at)); } Press(0, Main.Of("POINTER_LEFT") != 0, at); Press(2, Main.Of("POINTER_RIGHT") != 0, at); int wheel = (int)Main.Of("WHEEL"); if (wheel != 0 && hover != null) hover.OnMouseWheel(new(hover, at, wheel)); if (focus != null && focus.OccupyPlayerInput) focus.Typed(G.Typed());
			var room = new Bounds(0, 0, Main.screenWidth, Main.screenHeight);
			foreach (var b in Bodies.ToArray()) if (b.Enabled) { b.HandleUpdateStatus(time); if (!b.Enabled) continue; if (b.Dirty) { b.Dirty = false; Layout.Do(b, room); } b.Place(room, Vector2.Zero); if (hover != null && In(hover, b)) G.Claim(b.Bounds.X, b.Bounds.Y, b.Bounds.Width, b.Bounds.Height); Paint.Whole(); b.HandleDraw(time); Paint.Whole(); }
			// A window may have more than its own box, or none: over what is pointed at the game does not take the mouse.
			if (hover != null) G.Claim(hover.Bounds.X, hover.Bounds.Y, hover.Bounds.Width, hover.Bounds.Height);
		}
	}

	/// Where everything lies: widths from the outside in (what fits its content from the inside out), then heights, then places in rows and columns.
	static class Layout
	{
		public static void Do(BaseBody b, Bounds room) { Wide(b, room.Width); Widths(b); High(b, room.Height); Heights(b); }
		static float Held(float v, Dimension least, Dimension? most, float room) { float a = least.CalculateSize(room); if (most is { } m) v = Math.Min(v, m.CalculateSize(room)); return Math.Max(v, a); }
		static List<UIView> Flow(UIElementGroup g) { var l = new List<UIView>(); foreach (var c in g.Children) if (!c.Invalid && c.Positioning is not (Positioning.Absolute or Positioning.Fixed)) l.Add(c); return l; }
		static bool Column(UIElementGroup g) => g.FlexDirection == FlexDirection.Column;
		/// Its width by itself, with its border and its padding.
		static void Wide(UIView v, float room)
		{
			float extra = v.Padding.Horizontal + 2 * v.Border; if (!v.FitWidth) { float w = Held(v.Width.CalculateSize(room), v.MinWidth, v.MaxWidth, room); v.W = Math.Max(v.BoxSizing == BoxSizing.Content ? w + extra : w, extra); v.Asked(v.W - extra); return; }
			float inner = v.OwnWidth(); if (v is UIElementGroup g) { inner = 0; var l = Flow(g); foreach (var c in l) { Wide(c, 0); inner = Column(g) ? Math.Max(inner, c.OuterW) : inner + c.OuterW; } if (!Column(g) && l.Count > 1) inner += (l.Count - 1) * g.Gap.Width; } v.W = Held(inner + extra, v.MinWidth, v.MaxWidth, room); v.Asked(v.W - extra);
		}
		static void High(UIView v, float room)
		{
			float extra = v.Padding.Vertical + 2 * v.Border; if (!v.FitHeight) { float h = Held(v.Height.CalculateSize(room), v.MinHeight, v.MaxHeight, room); v.H = Math.Max(v.BoxSizing == BoxSizing.Content ? h + extra : h, extra); return; }
			float inner = v.OwnHeight(); if (v is UIElementGroup g) { inner = 0; foreach (var c in Flow(g)) High(c, 0); bool column = Column(g); foreach (var l in Lines(g)) { float m = 0; foreach (var c in l) m = column ? m + c.OuterH : Math.Max(m, c.OuterH); if (column) inner = Math.Max(inner, m + (l.Count - 1) * g.Gap.Height); else inner += m; } if (!column) inner += Math.Max(0, g.Rows.Count - 1) * g.Gap.Height; } v.H = Held(inner + extra, v.MinHeight, v.MaxHeight, room);
		}
		static List<List<UIView>> Lines(UIElementGroup g) => g.Rows;
		static List<List<UIView>> Broken(UIElementGroup g, bool wrap, float room, bool high)
		{
			var all = new List<List<UIView>>(); List<UIView> now = null; float used = 0, gap = high ? g.Gap.Height : g.Gap.Width; foreach (var c in Flow(g)) { float s = high ? c.OuterH : c.OuterW; if (now == null || wrap && used + gap + s > room + 0.01f) { all.Add(now = new()); used = s; } else used += gap + s; now.Add(c); } return all;
		}
		/// What is over goes to those that grow, what is missing comes from those that shrink.
		static void Share(List<UIView> line, float room, float gap, bool high)
		{
			float used = (line.Count - 1) * gap, grow = 0, shrink = 0; foreach (var c in line) { float s = high ? c.OuterH : c.OuterW; used += s; grow += c.FlexGrow; shrink += c.FlexShrink * s; } float over = room - used;
			if (over > 0 && grow > 0) { if (grow < 1) grow = 1; foreach (var c in line) if (c.FlexGrow > 0) Add(c, over * c.FlexGrow / grow, high, room); } else if (over < 0 && shrink > 0) foreach (var c in line) if (c.FlexShrink > 0) Add(c, over * c.FlexShrink * (high ? c.OuterH : c.OuterW) / shrink, high, room);
		}
		static void Add(UIView c, float v, bool high, float room) { if (high) c.H = Math.Max(Held(c.H + v, c.MinHeight, c.MaxHeight, room), c.Padding.Vertical + 2 * c.Border); else { c.W = Math.Max(Held(c.W + v, c.MinWidth, c.MaxWidth, room), c.Padding.Horizontal + 2 * c.Border); c.Asked(c.InnerW); } }
		static void Widths(UIView v)
		{
			if (v is not UIElementGroup g) return; float room = g.InnerW; foreach (var c in g.Children) if (!c.Invalid) Wide(c, room); bool column = Column(g); g.Rows = column ? Broken(g, false, 0, true) : Broken(g, g.FlexWrap && !g.FitWidth, room, false);
			if (!column) foreach (var l in g.Rows) Share(l, room, g.Gap.Width, false); else if (g.CrossAlignment == CrossAlignment.Stretch) foreach (var l in g.Rows) foreach (var c in l) if (c.OuterW < room) { c.W = Math.Max(0, room - c.Margin.Horizontal); c.Asked(c.InnerW); } foreach (var c in g.Children) if (!c.Invalid) Widths(c);
		}
		static void Heights(UIView v)
		{
			if (v is not UIElementGroup g) return; float room = g.InnerH; foreach (var c in g.Children) if (!c.Invalid) High(c, room); bool column = Column(g);
			if (column) { if (g.FlexWrap && !g.FitHeight) g.Rows = Broken(g, true, room, true); foreach (var l in g.Rows) Share(l, room, g.Gap.Height, true); }
			else
			{
				var tall = new float[g.Rows.Count]; float used = Math.Max(0, tall.Length - 1) * g.Gap.Height; for (int i = 0; i < tall.Length; i++) { foreach (var c in g.Rows[i]) tall[i] = Math.Max(tall[i], c.OuterH); used += tall[i]; } if (g.CrossContentAlignment == CrossContentAlignment.Stretch && used < room) for (int i = 0; i < tall.Length; i++) tall[i] += (room - used) / tall.Length;
				if (g.CrossAlignment == CrossAlignment.Stretch) for (int i = 0; i < tall.Length; i++) foreach (var c in g.Rows[i]) if (c.OuterH < tall[i]) c.H = Math.Max(0, tall[i] - c.Margin.Vertical); g.Cross = tall;
			}
			foreach (var c in g.Children) if (!c.Invalid) Heights(c); Lie(g, column);
		}
		static void Lie(UIElementGroup g, bool column)
		{
			int n = g.Rows.Count; if (n == 0) return; float main = column ? g.InnerH : g.InnerW, cross = column ? g.InnerW : g.InnerH, gap = column ? g.Gap.Height : g.Gap.Width, between = column ? g.Gap.Width : g.Gap.Height; var size = g.Cross;
			if (column) { size = new float[n]; float all = (n - 1) * between; for (int i = 0; i < n; i++) { foreach (var c in g.Rows[i]) size[i] = Math.Max(size[i], c.OuterW); all += size[i]; } if (g.CrossContentAlignment == CrossContentAlignment.Stretch && all < cross) for (int i = 0; i < n; i++) size[i] += (cross - all) / n; }
			float used = 0; foreach (float s in size) used += s; float at = 0, step = between, left = cross - used - (n - 1) * between; switch (g.CrossContentAlignment) { case CrossContentAlignment.Center: at = left / 2; break; case CrossContentAlignment.End: at = left; break; case CrossContentAlignment.SpaceEvenly: at = step = (cross - used) / (n + 1); break; case CrossContentAlignment.SpaceBetween: if (n > 1) step = (cross - used) / (n - 1); break; }
			for (int i = 0; i < n; at += size[i++] + step)
			{
				var l = g.Rows[i]; float taken = 0; foreach (var c in l) taken += column ? c.OuterH : c.OuterW; float a = 0, d = gap, over = main - taken - (l.Count - 1) * gap; switch (g.MainAlignment) { case MainAlignment.Center: a = over / 2; break; case MainAlignment.End: a = over; break; case MainAlignment.SpaceEvenly: a = d = (main - taken) / (l.Count + 1); break; case MainAlignment.SpaceBetween: d = l.Count > 1 ? (main - taken) / (l.Count - 1) : 0; break; }
				foreach (var c in l) { float o = column ? c.OuterW : c.OuterH, b = at + (g.CrossAlignment switch { CrossAlignment.Center => (size[i] - o) / 2, CrossAlignment.End => size[i] - o, _ => 0 }); c.Lies = column ? new(b, a) : new(a, b); a += (column ? c.OuterH : c.OuterW) + d; }
			}
		}
	}
}
namespace SilkyUIFramework.Attributes { public enum InterfaceScaleType { None, Game, UI } public class XmlElementMappingAttribute : Attribute { public XmlElementMappingAttribute(string n) { } } }
namespace SilkyUIFramework.Extensions { public static class RenderTargetExtensions { public static Vector2 get_SizeVec2(RenderTarget2D t) => default; } public static class UIElementExtensions { public static T Join<T>(this T v, UIElementGroup to) where T : UIView { to.AddChild(v); return v; } } }
/// A window that is faded is drawn faded here, not into a picture of its own first.
namespace SilkyUIFramework.Graphics2D { public static class SDFRectangle { public static void SampleVersion(Texture2D t, Vector2 p, Vector2 s, Vector2 a, Vector2 b, Vector4 r, Color c, Matrix m) { } } }
namespace SilkyUIFramework.Animation
{
	public enum AnimationTimerStatus { Updating, ReverseUpdating, Completed, ReverseCompleted }
	/// From 0 to `max`, fast first and slower the nearer it is.
	public class AnimationTimer
	{
		public float Speed, Timer, TimerMax; public AnimationTimerStatus Status = AnimationTimerStatus.ReverseCompleted; public AnimationTimer(float speed = 5, float max = 100) { Speed = speed; TimerMax = max; } public bool IsUpdating => Status is AnimationTimerStatus.Updating or AnimationTimerStatus.ReverseUpdating; public bool IsCompleted => Status is AnimationTimerStatus.Completed or AnimationTimerStatus.ReverseCompleted; public bool IsForward => Status is AnimationTimerStatus.Updating or AnimationTimerStatus.Completed; public bool IsReverse => !IsForward; public bool IsForwardCompleted => Status == AnimationTimerStatus.Completed; public bool IsReverseCompleted => Status == AnimationTimerStatus.ReverseCompleted; public float Schedule => Timer / TimerMax;
		public virtual void StartUpdate(bool reset = false) { if (reset) Timer = 0; else if (Status == AnimationTimerStatus.Completed) return; Status = AnimationTimerStatus.Updating; } public virtual void StartReverseUpdate(bool reset = false) { if (reset) Timer = TimerMax; else if (Status == AnimationTimerStatus.ReverseCompleted) return; Status = AnimationTimerStatus.ReverseUpdating; }
		public virtual void Update(GameTime t) { float s = Math.Min(1, 60f * (float)t.ElapsedGameTime.TotalSeconds / Speed); if (Status == AnimationTimerStatus.Updating) { Timer += (TimerMax - Timer) * s; if (TimerMax - Timer < TimerMax * 0.0001f) { Timer = TimerMax; Status = AnimationTimerStatus.Completed; } } else if (Status == AnimationTimerStatus.ReverseUpdating) { Timer -= Timer * s; if (Timer < TimerMax * 0.0001f) { Timer = 0; Status = AnimationTimerStatus.ReverseCompleted; } } }
		public Color Lerp(Color a, Color b) => Color.Lerp(a, b, Schedule); public Vector2 Lerp(Vector2 a, Vector2 b) => a + (b - a) * Schedule; public float Lerp(float a, float b) => a + (b - a) * Schedule;
	}
}
namespace SilkyUIFramework.Elements
{
	public delegate void MouseEventHandler(UIView sender, UIMouseEvent evt); public class ContentChangedEventArgs : EventArgs { public string Text { get; } public ContentChangedEventArgs(string t) { Text = t; } } public delegate void ContentChangedEventHandler(UITextView sender, ContentChangedEventArgs e);
	public class UIView
	{
		// ---- What it is
		public SilkyUI SilkyUI { get; internal set; } public UIElementGroup Parent { get; internal set; } public AnimationTimer HoverTimer { get; } = new(); public bool IsMouseHovering { get; private set; } public bool IsFocus => SilkyUISystem.Focused(this); public bool IgnoreMouseInteraction { get; set; } public bool Selectable { get; set; } = true; public bool OccupyPlayerInput { get; set; } public int ZIndex { get; set; } public Color BackgroundColor { get; set; } public Color BorderColor { get; set; } public Vector4 BorderRadius { get; set; } public HiddenBox HiddenBox { get; set; } = HiddenBox.Inner; public Vector2 DragOffset { get; set; } public Anchor Left { get; set; } public Anchor Top { get; set; } public Positioning Positioning { get => positioning; set { positioning = value; Changed(); } }
		Dimension width, height, minWidth, minHeight; Dimension? maxWidth, maxHeight; bool fitWidth, fitHeight, invalid; float border, grow, shrink; Margin margin, padding; BoxSizing sizing; Positioning positioning; internal bool Dirty = true;
		public Dimension Width { get => width; set { width = value; Changed(); } } public Dimension Height { get => height; set { height = value; Changed(); } } public Dimension MinWidth { get => minWidth; set { minWidth = value; Changed(); } } public Dimension MinHeight { get => minHeight; set { minHeight = value; Changed(); } } internal Dimension? MaxWidth { get => maxWidth; set { maxWidth = value; Changed(); } } internal Dimension? MaxHeight { get => maxHeight; set { maxHeight = value; Changed(); } } public bool FitWidth { get => fitWidth; set { if (fitWidth != value) { fitWidth = value; Changed(); } } } public bool FitHeight { get => fitHeight; set { if (fitHeight != value) { fitHeight = value; Changed(); } } } public bool Invalid { get => invalid; set { if (invalid != value) { invalid = value; Changed(); } } } public float Border { get => border; set { if (border != value) { border = value; Changed(); } } } public float FlexGrow { get => grow; set { grow = value; Changed(); } } public float FlexShrink { get => shrink; set { shrink = value; Changed(); } } public Margin Margin { get => margin; set { margin = value; Changed(); } } public Margin Padding { get => padding; set { padding = value; Changed(); } } public BoxSizing BoxSizing { get => sizing; set { sizing = value; Changed(); } }
		public void SetPadding(float p) => Padding = new(p); public void SetPadding(float x, float y) => Padding = new(x, y); public void SetWidth(float? px = null, float? percent = null) => Width = new(px ?? width.Pixels, percent ?? width.Percent); public void SetHeight(float? px = null, float? percent = null) => Height = new(px ?? height.Pixels, percent ?? height.Percent); public void SetSize(float? w = null, float? h = null, float? wp = null, float? hp = null) { SetWidth(w, wp); SetHeight(h, hp); } static Anchor With(Anchor a, float? x, float? p, float? n) => new(x ?? a.Pixels, p ?? a.Percent, n ?? a.Alignment); public void SetLeft(float? px = null, float? percent = null, float? alignment = null) => Left = With(Left, px, percent, alignment); public void SetTop(float? px = null, float? percent = null, float? alignment = null) => Top = With(Top, px, percent, alignment);
		/// Everything it lies in is measured again.
		protected internal void Changed() { UIView v = this; while (v.Parent != null) v = v.Parent; v.Dirty = true; }
		// ---- Where it lies
		internal float W, H; internal Vector2 Lies; internal float OuterW => W + margin.Horizontal; internal float OuterH => H + margin.Vertical; internal float InnerW => Math.Max(0, W - padding.Horizontal - 2 * border); internal float InnerH => Math.Max(0, H - padding.Vertical - 2 * border); internal virtual float OwnWidth() => 0; internal virtual float OwnHeight() => 0; internal virtual void Asked(float inner) { } public Bounds Bounds; public Bounds InnerBounds { get; private set; } public Bounds OuterBounds => new(Bounds.X - margin.Left, Bounds.Y - margin.Top, OuterW, OuterH);
		internal virtual void Place(Bounds room, Vector2 scroll)
		{
			float x = room.X + Left.CalculatePosition(room.Width, OuterW) + DragOffset.X + margin.Left, y = room.Y + Top.CalculatePosition(room.Height, OuterH) + DragOffset.Y + margin.Top; if (positioning is not (Positioning.Absolute or Positioning.Fixed)) { x += Lies.X + scroll.X; y += Lies.Y + scroll.Y; }
			Bounds = new(x, y, W, H); InnerBounds = new(x + border + padding.Left, y + border + padding.Top, InnerW, InnerH);
		}
		// ---- Its life
		bool begun; internal virtual void Initialize() { if (begun) return; begun = true; OnInitialize(); } protected virtual void OnInitialize() { } protected virtual void OnEnterTree() { } protected virtual void OnExitTree() { } internal virtual void Enters(SilkyUI ui) { SilkyUI = ui; OnEnterTree(); } internal virtual void Leaves() { OnExitTree(); SilkyUI = null; } public void Remove() => Parent?.RemoveChild(this);
		public event Action<GameTime> OnUpdate, OnUpdateStatus; protected virtual void Update(GameTime t) { } protected virtual void UpdateStatus(GameTime t) { if (IsMouseHovering) HoverTimer.StartUpdate(); else HoverTimer.StartReverseUpdate(); HoverTimer.Update(t); } internal virtual void HandleUpdate(GameTime t) { OnUpdate?.Invoke(t); Update(t); } internal virtual void HandleUpdateStatus(GameTime t) { OnUpdateStatus?.Invoke(t); UpdateStatus(t); }
		internal virtual void HandleDraw(GameTime t) => Draw(t, Main.spriteBatch);
		protected virtual void Draw(GameTime t, SpriteBatch b) { Vector2 p = Bounds.Position, s = Bounds.Size; if (border > 0 && BorderColor == Color.Transparent) Paint.Box(p + new Vector2(border), s - new Vector2(border * 2), new(Math.Max(0, BorderRadius.X - border), Math.Max(0, BorderRadius.Y - border), Math.Max(0, BorderRadius.Z - border), Math.Max(0, BorderRadius.W - border)), BackgroundColor, 0, Color.Transparent); else Paint.Box(p, s, BorderRadius, BackgroundColor, border, BorderColor); }
		// ---- The mouse and the keys
		public event MouseEventHandler LeftMouseDown, RightMouseDown, MiddleMouseDown, LeftMouseUp, RightMouseUp, MiddleMouseUp, LeftMouseClick, RightMouseClick, MiddleMouseClick, MouseEnter, MouseLeave, GotFocus, LostFocus; public virtual bool ContainsPoint(Vector2 p) => Bounds.Contains(p); internal virtual UIView GetElementAt(Vector2 p) => !invalid && Selectable && !IgnoreMouseInteraction && ContainsPoint(p) ? this : null; internal virtual void Typed(string s) { }
		UIMouseEvent Up(UIMouseEvent e) { e.Previous = this; return e; }
		public virtual void OnLeftMouseDown(UIMouseEvent e) { LeftMouseDown?.Invoke(this, e); Parent?.OnLeftMouseDown(Up(e)); } public virtual void OnRightMouseDown(UIMouseEvent e) { RightMouseDown?.Invoke(this, e); Parent?.OnRightMouseDown(Up(e)); } public virtual void OnMiddleMouseDown(UIMouseEvent e) { MiddleMouseDown?.Invoke(this, e); Parent?.OnMiddleMouseDown(Up(e)); } public virtual void OnLeftMouseUp(UIMouseEvent e) { LeftMouseUp?.Invoke(this, e); Parent?.OnLeftMouseUp(Up(e)); } public virtual void OnRightMouseUp(UIMouseEvent e) { RightMouseUp?.Invoke(this, e); Parent?.OnRightMouseUp(Up(e)); } public virtual void OnMiddleMouseUp(UIMouseEvent e) { MiddleMouseUp?.Invoke(this, e); Parent?.OnMiddleMouseUp(Up(e)); } public virtual void OnLeftMouseClick(UIMouseEvent e) { LeftMouseClick?.Invoke(this, e); Parent?.OnLeftMouseClick(Up(e)); } public virtual void OnRightMouseClick(UIMouseEvent e) { RightMouseClick?.Invoke(this, e); Parent?.OnRightMouseClick(Up(e)); } public virtual void OnMiddleMouseClick(UIMouseEvent e) { MiddleMouseClick?.Invoke(this, e); Parent?.OnMiddleMouseClick(Up(e)); }
		internal void OnMouseDown(MouseButtonType b, UIMouseEvent e) { if (b == MouseButtonType.Left) OnLeftMouseDown(e); else if (b == MouseButtonType.Right) OnRightMouseDown(e); else OnMiddleMouseDown(e); } internal void OnMouseUp(MouseButtonType b, UIMouseEvent e) { if (b == MouseButtonType.Left) OnLeftMouseUp(e); else if (b == MouseButtonType.Right) OnRightMouseUp(e); else OnMiddleMouseUp(e); } internal void OnMouseClick(MouseButtonType b, UIMouseEvent e) { if (b == MouseButtonType.Left) OnLeftMouseClick(e); else if (b == MouseButtonType.Right) OnRightMouseClick(e); else OnMiddleMouseClick(e); }
		public virtual void OnMouseEnter(UIMouseEvent e) { IsMouseHovering = true; MouseEnter?.Invoke(this, e); Parent?.OnMouseEnter(Up(e)); } public virtual void OnMouseLeave(UIMouseEvent e) { IsMouseHovering = false; MouseLeave?.Invoke(this, e); Parent?.OnMouseLeave(Up(e)); } public virtual void OnMouseWheel(UIScrollWheelEvent e) { Up(e); Parent?.OnMouseWheel(e); } public virtual void OnGotFocus(UIMouseEvent e) { GotFocus?.Invoke(this, e); Parent?.OnGotFocus(Up(e)); } public virtual void OnLostFocus(UIMouseEvent e) { LostFocus?.Invoke(this, e); Parent?.OnLostFocus(Up(e)); }
	}
	public class UIElementGroup : UIView
	{
		readonly List<UIView> children = new(); public IReadOnlyList<UIView> Children => children; FlexDirection direction; MainAlignment main; CrossAlignment cross; CrossContentAlignment content = CrossContentAlignment.Stretch; bool wrap; Size gap; internal List<List<UIView>> Rows = new(); internal float[] Cross = new float[0]; internal Vector2 Scroll;
		public LayoutType LayoutType { get; set; } public FlexDirection FlexDirection { get => direction; set { direction = value; Changed(); } } public MainAlignment MainAlignment { get => main; set { main = value; Changed(); } } public CrossAlignment CrossAlignment { get => cross; set { cross = value; Changed(); } } public CrossContentAlignment CrossContentAlignment { get => content; set { content = value; Changed(); } } public bool FlexWrap { get => wrap; set { wrap = value; Changed(); } } public Size Gap { get => gap; set { gap = value; Changed(); } } public void SetGap(float g) => Gap = new(g); public void SetGap(float w, float h) => Gap = new(w, h); public bool OverflowHidden { get; set; } public bool IndependentRenderTarget { get; set; } = true; public bool DisableMouseInteraction { get; set; }
		public virtual bool HasChild(UIView v) => children.Contains(v); public void AddChild(UIView v, int? at = null) { if (v == null || v == this) return; v.Parent?.RemoveChild(v); if (at is { } i && i >= 0 && i < children.Count) children.Insert(i, v); else children.Add(v); v.Parent = this; Changed(); if (SilkyUI != null) { v.Enters(SilkyUI); } if (started) v.Initialize(); } public void RemoveChild(UIView v) { if (!children.Remove(v)) return; Changed(); v.Parent = null; if (SilkyUI != null) v.Leaves(); } public void RemoveAllChildren() { var all = children.ToArray(); children.Clear(); Changed(); foreach (var v in all) { v.Parent = null; if (SilkyUI != null) v.Leaves(); } }
		bool started; internal override void Initialize() { base.Initialize(); started = true; foreach (var c in children.ToArray()) c.Initialize(); } internal override void Enters(SilkyUI ui) { base.Enters(ui); foreach (var c in children.ToArray()) if (c.SilkyUI == null) c.Enters(ui); } internal override void Leaves() { base.Leaves(); foreach (var c in children.ToArray()) c.Leaves(); }
		internal override void HandleUpdate(GameTime t) { base.HandleUpdate(t); foreach (var c in children.ToArray()) if (!c.Invalid) c.HandleUpdate(t); } internal override void HandleUpdateStatus(GameTime t) { base.HandleUpdateStatus(t); foreach (var c in children.ToArray()) if (!c.Invalid) c.HandleUpdateStatus(t); }
		internal override void Place(Bounds room, Vector2 scroll) { base.Place(room, scroll); foreach (var c in children) if (!c.Invalid) c.Place(c.Positioning == Positioning.Fixed ? new(0, 0, Main.screenWidth, Main.screenHeight) : InnerBounds, Scroll); }
		Bounds Seen => HiddenBox switch { HiddenBox.Outer => OuterBounds, HiddenBox.Middle => Bounds, _ => new(Bounds.X + Border, Bounds.Y + Border, Bounds.Width - 2 * Border, Bounds.Height - 2 * Border) }; bool Ordered { get { foreach (var c in children) if (c.ZIndex != 0) return true; return false; } } internal List<UIView> InOrder() { if (!Ordered) return children; var l = new List<UIView>(children); l.Sort((a, b) => a.ZIndex.CompareTo(b.ZIndex)); return l; }
		internal override void HandleDraw(GameTime t) { base.HandleDraw(t); if (children.Count == 0) return; if (OverflowHidden) Paint.In(Seen); var look = Seen; foreach (var c in InOrder().ToArray()) if (!c.Invalid && (!OverflowHidden || c.OuterBounds.Intersects(look))) c.HandleDraw(t); if (OverflowHidden) Paint.Out(); }
		internal override UIView GetElementAt(Vector2 p) { if (Invalid || DisableMouseInteraction) return null; if (!OverflowHidden || Seen.Contains(p)) { var l = InOrder(); for (int i = l.Count - 1; i >= 0; i--) if (l[i].GetElementAt(p) is { } v) return v; } return base.GetElementAt(p); }
	}
	[Made("RegisterUIAttribute")]
	public class BaseBody : UIElementGroup
	{
		internal int Rank; float opacity = 1; public BaseBody() { SetSize(480, 270); Gap = new(10); Positioning = Positioning.Fixed; Border = 2; BorderColor = Color.Black; BackgroundColor = Color.White * 0.25f; FlexDirection = FlexDirection.Column; } public virtual bool Enabled { get; set; } = true; public virtual bool IsInteractable => true; public bool EnableBlur { get; set; } public virtual IEnumerable<UIView> BlurElements => new UIView[] { this }; public float Opacity { get => opacity; set => opacity = MathHelper.Clamp(value, 0, 1); } public bool UseRenderTarget { get; set; } public Matrix RenderTargetMatrix = Matrix.Identity;
		protected virtual void DrawRenderTarget(SpriteBatch b, RenderTarget2D t, Vector2 at) { } internal override void HandleDraw(GameTime t) { if (UseRenderTarget) DrawWithRenderTarget(t, Main.spriteBatch); else base.HandleDraw(t); }
		/// The matrix counts in the window's points, not in those of the interface.
		protected virtual void DrawWithRenderTarget(GameTime t, SpriteBatch b) { if (Opacity <= 0) return; Paint.Alpha = Opacity; Paint.Scale = RenderTargetMatrix.M11; Paint.X = RenderTargetMatrix.M41 / Main.UIScale; Paint.Y = RenderTargetMatrix.M42 / Main.UIScale; base.HandleDraw(t); Paint.Whole(); }
	}
	public class UITextView : UIView
	{
		string text = ""; float scale = 1; protected int Kind = 1; protected Vector2 TextSize; public UITextView() { FitWidth = FitHeight = true; Size1(); } protected virtual string Shown => text; protected void Size1() { var s = Shown; TextSize = new(G.TextWidth(Kind, s), G.TextHeight(Kind, s == "" ? "A" : s)); }
		public event ContentChangedEventHandler ContentChanged; public virtual string Text { get => text; set { if (value == null || value == text) return; text = value; Took(); Size1(); if (FitWidth || FitHeight) Changed(); ContentChanged?.Invoke(this, new(value)); } } protected virtual void Took() { } public float TextScale { get => scale; set { if (scale != value) { scale = value; Changed(); } } } public Color TextColor { get; set; } = Color.White; public Color TextBorderColor { get; set; } = Color.Black; public float TextBorder { get; set; } = 2; public Vector2 TextAlign { get; set; } public Vector2 TextOffset { get; set; } public Vector2 TextPercentOffset { get; set; } public Vector2 TextPercentOrigin { get; set; } public float TextRotation { get; set; } public void UseDeathText() { Kind = 2; Size1(); Changed(); } public DynamicSpriteFont Font => (Kind == 2 ? FontAssets.DeathText : FontAssets.MouseText).Value;
		internal override float OwnWidth() => TextSize.X * scale; internal override float OwnHeight() => TextSize.Y * scale; protected Vector2 Start() { Vector2 room = InnerBounds.Size, s = TextSize * scale, p = InnerBounds.Position + TextOffset + TextPercentOffset * room + TextAlign * (room - s) - TextPercentOrigin * s; p.Y += scale * (Kind == 2 ? 15.5f : 5.5f); return p; }
		protected override void Draw(GameTime t, SpriteBatch b) { base.Draw(t, b); Paint.Text(Kind, Start(), scale, Shown, TextColor, TextBorder, TextBorderColor); }
	}
	/// One line to write in.
	public class SUIEditText : UITextView
	{
		int at; double blinks; public string Placeholder { get => holder; set { holder = value ?? ""; Size1(); } } string holder = ""; public Color CursorFlashColor { get; set; } public Color CursorColor { get; set; } = Color.White; public event Action<UIView> OnEnterKeyDown; public SUIEditText() { OccupyPlayerInput = true; } protected override string Shown => Text == "" ? holder ?? "" : Text; protected override void Took() { if (at > Text.Length) at = Text.Length; }
		void Put(int from, int to, string with) { string s = Text; at = from + with.Length; Text = s.Substring(0, from) + with + s.Substring(to); }
		internal override void Typed(string s) { if (s == null || s == "") return; blinks = 0.5; foreach (char c in s) switch ((int)c) { case 8: if (at > 0) Put(at - 1, at, ""); break; case 127: if (at < Text.Length) Put(at, at + 1, ""); break; case 13: OnEnterKeyDown?.Invoke(this); break; case 27: SilkyUISystem.Focus(null); return; case 17: if (at > 0) at--; break; case 18: if (at < Text.Length) at++; break; case 1: at = 0; break; case 5: at = Text.Length; break; default: if (c >= ' ') Put(at, at, c.ToString()); break; } }
		public override void OnLeftMouseDown(UIMouseEvent e) { float x = (e.MousePosition.X - Start().X) / TextScale; at = Text.Length; for (int i = 0; i < Text.Length; i++) { float a = G.TextWidth(Kind, Text.Substring(0, i)), b = G.TextWidth(Kind, Text.Substring(0, i + 1)); if (x < (a + b) / 2) { at = i; break; } } blinks = 0.5; base.OnLeftMouseDown(e); }
		protected override void UpdateStatus(GameTime t) { base.UpdateStatus(t); if (!IsFocus) { CursorFlashColor = Color.Transparent; return; } CursorFlashColor = CursorColor * (float)(blinks < 1 ? blinks : 2 - blinks); blinks = (blinks + t.ElapsedGameTime.TotalSeconds) % 2; }
		protected override void Draw(GameTime t, SpriteBatch b) { Color c = TextColor, r = TextBorderColor; if (Text == "") { TextColor = Color.Gray; TextBorderColor = Color.Black; } base.Draw(t, b); TextColor = c; TextBorderColor = r; if (CursorFlashColor != Color.Transparent) { var p = InnerBounds; float h = TextSize.Y * TextScale * 0.8f, y = p.Y + TextAlign.Y * (p.Height - h); Paint.Box(new(Start().X + G.TextWidth(Kind, Text.Substring(0, at)) * TextScale, y), new(2, h), default, CursorFlashColor, 0, Color.Transparent); } }
	}
	public class SUIImage : UIView
	{
		Asset<Texture2D> picture; public Asset<Texture2D> Texture2D { get => picture; set { picture = value; Changed(); } } public Color ImageColor { get; set; } = Color.White; public Vector2 ImageScale { get; set; } = Vector2.One; public Vector2 ImageAlign { get; set; } public Vector2 ImageOffset { get; set; } public Vector2 ImagePercent { get; set; } public Vector2 ImageOriginPercent { get; set; } public SUIImage() { SetSize(30, 30); } public SUIImage(Asset<Texture2D> t) { picture = t; FitWidth = FitHeight = true; } internal override float OwnWidth() => picture?.Value?.Width ?? 0; internal override float OwnHeight() => picture?.Value?.Height ?? 0;
		protected override void Draw(GameTime t, SpriteBatch b) { base.Draw(t, b); if (picture?.Value is not { } p) return; Vector2 room = InnerBounds.Size, s = new(p.Width, p.Height); Paint.Picture(p.Name, InnerBounds.Position + ImageOffset + room * ImagePercent + (room - s * ImageScale) * ImageAlign, ImageScale, ImageColor, 0, s * ImageOriginPercent); }
	}
	/// Only shows an item: putting some into it is not here.
	public class SUIItemSlot : UIView
	{
		public virtual Item Item { get; set; } = new(); public bool DisplayItemInfo { get; set; } = true; public bool DisplayItemStack { get; set; } = true; public bool AlwaysDisplayItemStack { get; set; } public bool ItemInteractive { get; set; } = true; public float ItemIconSizeLimit { get; set; } = 32; public float ItemScale { get; set; } = 1; public Color ItemColor { get; set; } = Color.White; public Vector2 ItemOffset { get; set; } public Vector2 ItemAlign { get; set; } = new(0.5f); public string StackFormat { get; set; } = "{0}"; public Vector2 StackAlign { get; set; } = new(0.18f, 0.9f); public SUIItemSlot() { Border = 2; BorderColor = Color.Black * 0.75f; BackgroundColor = Color.Black * 0.5f; }
		protected override void Draw(GameTime t, SpriteBatch b)
		{
			base.Draw(t, b); if (Item == null || Item.IsAir) return; if (DisplayItemInfo && IsMouseHovering) G.HintItem(Item.type, Item.stack); Vector2 room = InnerBounds.Size, p = InnerBounds.Position; var m = p + ItemOffset + room * ItemAlign;
			if (ItemAlign.X != 0.5f || ItemAlign.Y != 0.5f) { Main.instance.LoadItem(Item.type); var s = Main.SizeOfItem(Item.type); float k = Math.Min(1, ItemIconSizeLimit / Math.Max(s.X, s.Y)) * ItemScale; m += s * k * (new Vector2(0.5f) - ItemAlign); } Paint.Icon(m, ItemIconSizeLimit, ItemScale, ItemColor, Item.type);
			if (AlwaysDisplayItemStack || DisplayItemStack && Item.stack > 1) { string n = string.Format(StackFormat, Item.stack); var s = new Vector2(G.TextWidth(0, n), G.TextHeight(0, n)) * 0.75f; Paint.Text(0, p + (room - s) * StackAlign, 0.75f, n, Color.White, 1.5f, Color.Black); }
		}
	}
	public class SUICross : UIView { public Size CrossSize { get; set; } = new(24); public float CrossBorderRadius { get; set; } = 4; public float CrossBorder { get; set; } = 2; public Color CrossBorderColor { get; set; } public Color CrossBackgroundColor { get; set; } public override void OnMouseEnter(UIMouseEvent e) { base.OnMouseEnter(e); SoundEngine.PlaySound(in SoundID.MenuTick); } protected override void Draw(GameTime t, SpriteBatch b) { base.Draw(t, b); Vector2 s = CrossSize; Paint.Cross(InnerBounds.Position + ((Vector2)InnerBounds.Size - s) * 0.5f, s, CrossBorderRadius, CrossBackgroundColor, CrossBorder, CrossBorderColor); } }
	public class SUIDividingLine : UIView { SUIDividingLine(Color c) { BackgroundColor = c; Selectable = false; } public static SUIDividingLine Horizontal(Color? c = null) { var l = new SUIDividingLine(c ?? SUIColor.Border * 0.75f); l.SetSize(0, 2, 1, 0); return l; } public static SUIDividingLine Vertical(Color? c = null) { var l = new SUIDividingLine(c ?? SUIColor.Border * 0.75f); l.SetSize(2, 0, 0, 1); return l; } }
	public class HorizontalRule : UIView { public HorizontalRule() { BackgroundColor = SUIColor.Border; Selectable = false; SetSize(0, 2, 1, 0); } } public class VerticalRule : UIView { public VerticalRule() { BackgroundColor = SUIColor.Border; Selectable = false; SetSize(2, 0, 0, 1); } }
	public class SUIDraggableView : UIElementGroup { Vector2 from; public bool Dragging { get; private set; } public UIElementGroup ControlTarget { get; set; } public SUIDraggableView() { BackgroundColor = Color.Black * 0.25f; } public override void OnLeftMouseDown(UIMouseEvent e) { base.OnLeftMouseDown(e); if (ControlTarget != null && e.Source == this) { Dragging = true; from = e.MousePosition - ControlTarget.DragOffset; } } public override void OnLeftMouseUp(UIMouseEvent e) { base.OnLeftMouseUp(e); Dragging = false; } protected override void UpdateStatus(GameTime t) { base.UpdateStatus(t); if (Dragging && ControlTarget != null) ControlTarget.DragOffset = Main.MouseScreen - from; } }
	/// How far a list has gone: a turn of the wheel says where to, and it goes there.
	public class SUIScrollbar : UIView
	{
		readonly SUIScrollView of; readonly AnimationTimer goes = new(); float start, to, now, held; bool drags; public SUIScrollbar(SUIScrollView v) { of = v; BorderRadius = new(2); BackgroundColor = Color.Black * 0.25f; } bool Across => of.Direction == Direction.Horizontal; float Room => Across ? of.Mask.InnerBounds.Width : of.Mask.InnerBounds.Height; float All => Across ? of.Container.OuterW : of.Container.OuterH; float Range => Math.Max(0, All - Room); float Long => Across ? InnerBounds.Width : InnerBounds.Height; float Bar => All <= 0 ? Long : MathHelper.Clamp(Long * Room / All, Math.Min(Long, 2 * (Across ? InnerBounds.Height : InnerBounds.Width)), Long); float Before => Range > 0 ? (Long - Bar) * now / Range : 0; static float Of(Vector2 p, bool x) => x ? p.X : p.Y;
		internal bool By(int d) { if (d < 0 ? to <= 0 && now <= 0 : now >= Range) return false; start = now; to = MathHelper.Clamp(to, 0, Range) + d; to = MathHelper.Clamp(to, 0, Range); goes.StartUpdate(true); return true; } public void ScrollToTop() { now = to = start = 0; }
		public override void OnLeftMouseDown(UIMouseEvent e) { drags = true; held = Of(e.MousePosition, Across) - Before; base.OnLeftMouseDown(e); } public override void OnLeftMouseUp(UIMouseEvent e) { drags = false; base.OnLeftMouseUp(e); }
		protected override void UpdateStatus(GameTime t) { base.UpdateStatus(t); goes.Update(t); now = MathHelper.Clamp(goes.IsForward ? goes.Lerp(start, to) : to, 0, Range); if (drags && Long > Bar) now = start = to = MathHelper.Clamp((Of(Main.MouseScreen, Across) - held) * Range / (Long - Bar), 0, Range); of.Container.Scroll = default; of.Mask.Scroll = Across ? new(-now, 0) : new(0, -now); }
		protected override void Draw(GameTime t, SpriteBatch b) { base.Draw(t, b); var p = InnerBounds; var at = Across ? new Vector2(p.X + Before, p.Y) : new(p.X, p.Y + Before); Vector2 s = Across ? new Vector2(Bar, p.Height) : new(p.Width, Bar); Paint.Box(at, s, new(2), Color.Black * (drags || new Bounds(at.X, at.Y, s.X, s.Y).Contains(Main.MouseScreen) ? 0.3f : 0.2f), 0, Color.Transparent); }
	}
	public class SUIScrollMask : UIElementGroup { public SUIScrollMask() { OverflowHidden = true; FlexGrow = FlexShrink = 1; SetSize(0, 0, 1, 1); } internal override UIView GetElementAt(Vector2 p) => ContainsPoint(p) ? base.GetElementAt(p) : null; }
	/// Of a long list only what can be seen is drawn.
	public class SUIScrollContainer : UIElementGroup { internal SUIScrollMask Mask; internal override void HandleDraw(GameTime t) { Draw(t, Main.spriteBatch); foreach (var c in InOrder().ToArray()) if (!c.Invalid && c.OuterBounds.Intersects(Mask.InnerBounds)) c.HandleDraw(t); } }
	public class SUIScrollView : UIElementGroup
	{
		public Direction Direction { get; } public SUIScrollbar ScrollBar { get; } public SUIScrollMask Mask { get; } public SUIScrollContainer Container { get; } public SUIScrollView(Direction direction = Direction.Vertical) { Direction = direction; Gap = new(8); AddChild(Mask = new()); Container = new() { Mask = Mask, FlexWrap = true, MainAlignment = MainAlignment.SpaceBetween, FitHeight = true, Gap = new(8) }; Container.SetSize(0, 0, 1, 1); Mask.AddChild(Container); AddChild(ScrollBar = new(this)); if (direction == Direction.Horizontal) { FlexDirection = FlexDirection.Column; ScrollBar.SetSize(0, 4, 1, 0); } else ScrollBar.SetSize(4, 0, 0, 1); }
		public override void OnMouseWheel(UIScrollWheelEvent e) { if (e.ScrollElement != null) return; if (ScrollBar.By(-e.ScrollDelta)) e.LockScroll(this); base.OnMouseWheel(e); }
	}
}
namespace SilkyUIFramework.UserInterfaces
{
	public enum MouseAnchor { TopLeft, TopRight, BottomLeft, BottomRight } public delegate bool MouseMenuCallback(string name, int index); public interface IMouseMenu { void OpenMenu(MouseAnchor anchor, Vector2 at, List<string> contents, MouseMenuCallback callback); }
	/// A small list at the pointer; a click beside it closes it.
	class MouseMenu : BaseBody, IMouseMenu
	{
		class Line : UITextView { public Line(string s) { Text = s; Padding = new(10, 6); BorderRadius = new(4); TextScale = 0.8f; MinWidth = new(125); } protected override void UpdateStatus(GameTime t) { base.UpdateStatus(t); BackgroundColor = Color.Black * HoverTimer.Lerp(0.25f, 0.4f); } }
		readonly AnimationTimer opens = new(3); readonly UIElementGroup box = new() { FlexDirection = FlexDirection.Column, FitWidth = true, FitHeight = true, Border = 2, BorderRadius = new(8), Positioning = Positioning.Absolute }; bool open; Vector2 place; MouseAnchor anchor; public MouseMenu() { Border = 0; BackgroundColor = default; SetSize(0, 0, 1, 1); box.Padding = new(4); box.Gap = new(4); box.CrossAlignment = CrossAlignment.Stretch; AddChild(box); } public override bool Enabled { get => open || !opens.IsReverseCompleted; set => open = value; } public override bool IsInteractable => open;
		public void OpenMenu(MouseAnchor a, Vector2 at, List<string> contents, MouseMenuCallback callback) { box.RemoveAllChildren(); for (int i = 0; i < contents.Count; i++) { int n = i; string s = contents[i]; var l = new Line(s); l.LeftMouseClick += (_, _) => { if (callback == null || callback(s, n)) open = false; }; box.AddChild(l); } anchor = a; place = at; open = true; opens.StartUpdate(true); } public override void OnLeftMouseDown(UIMouseEvent e) { if (e.Source == this) open = false; base.OnLeftMouseDown(e); }
		protected override void UpdateStatus(GameTime t) { base.UpdateStatus(t); if (open) opens.StartUpdate(); else opens.StartReverseUpdate(); opens.Update(t); box.BorderColor = SUIColor.Border; box.BackgroundColor = SUIColor.Background * 0.75f; float x = place.X - (anchor is MouseAnchor.TopRight or MouseAnchor.BottomRight ? box.W : 0), y = place.Y - (anchor is MouseAnchor.BottomLeft or MouseAnchor.BottomRight ? box.H : 0); box.Left = new(x); box.Top = new(y + opens.Lerp(10, 0)); UseRenderTarget = opens.IsUpdating; Opacity = opens.Lerp(0, 1); }
	}
}
