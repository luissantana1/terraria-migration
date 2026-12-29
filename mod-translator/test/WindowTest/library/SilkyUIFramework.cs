// Only the names that WindowTest asks of the library, so that it can be compiled: what they do is in `kit/`, as for any mod built on the real one.
using System; using Microsoft.Xna.Framework;
namespace SilkyUIFramework.Attributes
{
	public enum InterfaceScaleType { None, Game, UI }
	[AttributeUsage(AttributeTargets.Class)] public class RegisterUIAttribute : Attribute { public RegisterUIAttribute(string layer, int priority, InterfaceScaleType scale) { } }
}
namespace SilkyUIFramework.Extensions { public static class UIElementExtensions { public static T Join<T>(this T v, Elements.UIElementGroup to) where T : Elements.UIView => v; } }
namespace SilkyUIFramework { public class UIMouseEvent { } }
namespace SilkyUIFramework.Elements
{
	public delegate void MouseEventHandler(UIView sender, UIMouseEvent evt);
	public class UIView
	{
		public event MouseEventHandler LeftMouseDown { add { } remove { } }
		public void SetLeft(float? px = null, float? percent = null, float? alignment = null) { }
		public void SetTop(float? px = null, float? percent = null, float? alignment = null) { }
		public void SetSize(float? w = null, float? h = null, float? wp = null, float? hp = null) { }
	}
	public class UIElementGroup : UIView { }
	public class UITextView : UIView { public virtual string Text { get; set; } }
	public class BaseBody : UIElementGroup { public virtual bool Enabled { get; set; } protected virtual void OnInitialize() { } }
}
