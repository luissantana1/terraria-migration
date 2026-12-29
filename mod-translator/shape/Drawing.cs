// What a mod draws into the interface with: names and forms only.
using System; using System.Collections.Generic; using Microsoft.Xna.Framework; using Microsoft.Xna.Framework.Graphics; using ReLogic.Content; using Terraria.Localization;
namespace Microsoft.Xna.Framework.Graphics
{
	public class Texture2D { public int Width => 0; public int Height => 0; } public enum SpriteEffects { None, FlipHorizontally, FlipVertically }
	public class SpriteBatch { public void Draw(Texture2D texture, Vector2 position, Rectangle? sourceRectangle, Color color, float rotation, Vector2 origin, float scale, SpriteEffects effects, float layerDepth) { } public void Draw(Texture2D texture, Rectangle destinationRectangle, Color color) { } }
}
namespace ReLogic.Content { public class Asset<T> where T : class { public T Value => null; } public enum AssetRequestMode { AsyncLoad, ImmediateLoad } }
namespace Terraria.Localization { public class LocalizedText { public string Value => ""; public string Format(params object[] args) => ""; public LocalizedText WithFormatArgs(params object[] args) => this; } public static class Language { public static string GetTextValue(string key) => ""; public static LocalizedText GetText(string key) => null; } }
namespace Terraria.UI
{
	public enum InterfaceScaleType { Game, UI, None } public delegate bool GameInterfaceDrawMethod();
	public class GameInterfaceLayer { public string Name => ""; } public class LegacyGameInterfaceLayer : GameInterfaceLayer { public LegacyGameInterfaceLayer(string name, GameInterfaceDrawMethod drawMethod, InterfaceScaleType scaleType = InterfaceScaleType.Game) { } }
}
namespace Terraria { public partial class Main { public static SpriteBatch spriteBatch; public static Main instance; public static int screenWidth, mouseX, mouseY; public static bool mouseLeft, mouseLeftRelease; public static Vector2 MouseScreen => default; public void MouseText(string cursorText, int rare = 0, byte diff = 0) { } } }
namespace Terraria.ModLoader { public static partial class ModContent { public static Asset<T> Request<T>(string name, AssetRequestMode mode = AssetRequestMode.AsyncLoad) where T : class => null; } }
