// The parts that mods made of code only stand on; the rest of tModLoader.cs.
#pragma warning disable
using System; using System.Collections.Generic; using System.IO; using Microsoft.Xna.Framework; using Terraria.DataStructures; using Terraria.ID; using Terraria.ModLoader;

namespace Microsoft.Xna.Framework
{
	public struct Point { public int X, Y; public Point(int x, int y) { X = x; Y = y; } public static bool operator ==(Point a, Point b) => false; public static bool operator !=(Point a, Point b) => false; public static Point operator +(Point a, Point b) => a; public static Point operator -(Point a, Point b) => a; }
	public partial struct Color { public static Color Orange => default; public static Color Green => default; public static Color Red => default; public static Color Yellow => default; }
	public class GameTime { }
}
namespace Microsoft.Xna.Framework.Input { public enum Keys { None = 0, A = 65, G = 71, V = 86, X = 88, OemTilde = 192, OemPipe = 220 } }
namespace Terraria.ID
{
	public enum SlopeType { Solid, SlopeDownLeft, SlopeDownRight, SlopeUpLeft, SlopeUpRight }
	public class TileID { public const ushort Iron = 6, Copper = 7, Gold = 8, Tin = 166; public class Sets { public static bool[] Ore; } }
}
namespace Terraria.Localization { public class NetworkText { } }
namespace Terraria.GameInput { public class TriggersSet { } }
namespace Terraria
{
	public struct Tile
	{
		public static bool operator ==(Tile a, Tile b) => false; public static bool operator !=(Tile a, Tile b) => false; public bool HasTile { get; set; } public bool IsHalfBlock { get; set; } public bool IsActuated { get; set; } public bool HasUnactuatedTile => false;
		public ref ushort TileType => throw null; public ref ushort WallType => throw null; public ref short TileFrameX => throw null; public ref short TileFrameY => throw null; public ref byte LiquidAmount => throw null; public SlopeType Slope { get; set; }
	}
	public class Tilemap { public Tile this[int x, int y] => default; }
	public static class Framing { public static Tile GetTileSafely(int x, int y) => default; public static Tile GetTileSafely(Point p) => default; }
	public class WorldGen
	{
		public static void KillTile(int i, int j, bool fail = false, bool effectOnly = false, bool noItem = false) { } public static bool InWorld(int x, int y, int fluff = 0) => false; public static void SquareTileFrame(int i, int j, bool resetFrame = true) { } public static bool SolidTile(int i, int j, bool noDoors = false) => false;
	}
	public class NetMessage { public static void SendData(int msgType, int remoteClient = -1, int ignoreClient = -1, Terraria.Localization.NetworkText text = null, int number = 0, float number2 = 0, float number3 = 0, float number4 = 0, int number5 = 0, int number6 = 0, int number7 = 0) { } public static void SendTileSquare(int whoAmi, int tileX, int tileY, int size, int changeType = 0) { } }
	public partial class Main { public static Tilemap tile; public static bool mouseRight, mouseRightRelease; public static void NewText(object o, Color? color = null) { } }
	public partial class Player { public Item HeldItem => null; public Item[] inventory, armor; }
	public partial class Item { public bool IsAir => false; }
}
namespace Terraria.ModLoader
{
	public partial class Mod { public string Name => ""; public ModPacket GetPacket(int capacity = 256) => null; public virtual void HandlePacket(BinaryReader reader, int whoAmI) { } }
	public sealed class ModPacket : BinaryWriter { public void Send(int toClient = -1, int ignoreClient = -1) { } }
	public class ModKeybind { public bool Current => false; public bool JustPressed => false; }
	public static class KeybindLoader { public static ModKeybind RegisterKeybind(Mod mod, string name, string key) => null; public static ModKeybind RegisterKeybind(Mod mod, string name, Microsoft.Xna.Framework.Input.Keys key) => null; }
	public abstract class GlobalTile : ModType { public virtual void KillTile(int i, int j, int type, ref bool fail, ref bool effectOnly, ref bool noItem) { } public virtual void NearbyEffects(int i, int j, int type, bool closer) { } public virtual void RandomUpdate(int i, int j, int type) { } public virtual void RightClick(int i, int j, int type) { } }
	public abstract class GlobalItem : ModType { public virtual bool CanUseItem(Item item, Player player) => true; public virtual void UpdateInventory(Item item, Player player) { } public virtual void Update(Item item, ref float gravity, ref float maxFallSpeed) { } }
	public abstract partial class GlobalProjectile : ModType { public virtual bool InstancePerEntity => false; public virtual void OnSpawn(Projectile projectile, Terraria.DataStructures.IEntitySource source) { } }
	public abstract partial class GlobalNPC : ModType { public virtual bool InstancePerEntity => false; public virtual void PostAI(NPC npc) { } public virtual void OnKill(NPC npc) { } public virtual void EditSpawnRate(Player player, ref int spawnRate, ref int maxSpawns) { } }
	public abstract partial class ModSystem : ModType { public virtual void OnModLoad() { } public virtual void Load() { } public virtual void PostUpdateWorld() { } public virtual void PostUpdateEverything() { } public virtual void OnWorldLoad() { } public virtual void ModifyInterfaceLayers(List<Terraria.UI.GameInterfaceLayer> layers) { } }
	public enum CommandType { Chat = 1, Server = 2, Console = 4, World = 8 } public interface CommandCaller { Player Player { get; } void Reply(string text, Color color = default); }
	public abstract class ModCommand : ModType { public abstract string Command { get; } public abstract CommandType Type { get; } public abstract void Action(CommandCaller caller, string input, string[] args); }
	public abstract partial class ModPlayer { public virtual void OnEnterWorld() { } public virtual void ProcessTriggers(Terraria.GameInput.TriggersSet triggersSet) { } }
	public static partial class ModContent { public static T GetInstance<T>() where T : class => null; }
}
namespace Terraria.ModLoader.Config
{
	public enum ConfigScope { ServerSide, ClientSide } public abstract class EntityDefinition { public string Mod, Name; public abstract int Type { get; } } public class TileDefinition : EntityDefinition { public TileDefinition(int type) { } public TileDefinition(string key) { } public override int Type => 0; } public class ItemDefinition : EntityDefinition { public ItemDefinition(int type) { } public ItemDefinition(string key) { } public override int Type => 0; }
	public abstract class ModConfig { public abstract ConfigScope Mode { get; } }
	public class RangeAttribute : Attribute { public RangeAttribute(int a, int b) { } public RangeAttribute(float a, float b) { } } public class IncrementAttribute : Attribute { public IncrementAttribute(int a) { } public IncrementAttribute(float a) { } } public class HeaderAttribute : Attribute { public HeaderAttribute(string a) { } }
}
