// Plan 76, 13-2: what the message code asks of the connection. By hand in crate::net; the translator reads this file beside vanilla's sources.
using System.IO;

namespace Terraria.Host;

public static class Wire
{
	/// Starts a message; the bytes written into it are what `Send` gives to a player (256: the server).
	public static extern BinaryWriter Writer();
	public static extern void Send(int to);
	public static extern BinaryReader Reader();
	/// `NetMessage.CompressTileBlock`.
	public static extern void TileBlock(BinaryWriter writer, int x, int y, short width, short height);
	public static extern void ReadTileBlock(BinaryReader reader);
	public static extern void ReadModule(int from);
	public static extern bool IsLocal(int player);
	public static extern bool IsBanned(int player);
	public static extern bool IsConnected(int player);
	/// What the menu shows while a client connects.
	public static extern void Status(string text);
	public static extern string Trimmed(string text);
}
