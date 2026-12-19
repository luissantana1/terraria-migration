using System;
using System.Collections.Generic;
using System.Globalization;
using System.Text;
using Terraria;
using Terraria.IO;

namespace Terraria.PortDiag;

// Plan 72, 10a.8b/c (menu lists, no bump, no input bit): the saved characters and worlds the title menu's select screens draw.
// The managed host reads the files once, with vanilla's own reads (`Main.LoadPlayers` and `Main.LoadWorlds`, the same calls the
// menu makes on open); the rows are sent every tick, before the snapshot. Reads only: nothing is written here (decision 128).
//
// Frame (u32 length, then the payload): kind u8 0x8C; u16 player count; per player: string path, string name, string file
// name, u8 favourite, i64 LastPlayed ticks, u8 difficulty, i64 play time (whole seconds), i32 life max, i32 mana max, u8 load
// status (0 ok). Then u16 world count; per world: string path, string name, string display name (GetWorldName cropped), string
// file name, u8 favourite, i64 LastPlayed ticks, i32 game mode, u8 flags (bit 0 hard mode, 1 corruption, 2 moonlord, 3 valid
// seed, 4 zenith, 5 drunk, 6 for the worthy, 7 not the bees), u8 flags2 (bit 0 anniversary, 1 don't starve, 2 remix, 3 no traps,
// 4 skyblock), string seed text, string full seed text, string full seed text cropped, string size name, string created text
// ("d MMMM yyyy", invariant), i32 load status (0 ok). A string is a u16 byte length then UTF-8 bytes; a null is empty.
internal static class MenuListFeed
{
	internal const byte MenuListKind = 0x8C;
	private const int MaxString = 0xFFFF;
	private static bool _loaded;

	/// The lists are read again at the next tick (after a favourite, a rename or a delete).
	internal static void Reload() { _loaded = false; }

	internal static byte[] Build()
	{
		if (!_loaded)
		{
			_loaded = true;
			Main.LoadPlayers();
			Main.LoadWorlds();
		}
		var b = new List<byte>(256);
		b.Add(MenuListKind);
		int np = Math.Min(Main.PlayerList.Count, 0xFFFF);
		U16(b, np);
		for (int i = 0; i < np; i++)
		{
			PlayerFileData p = Main.PlayerList[i];
			Str(b, p.Path);
			Str(b, p.Name);
			Str(b, p.GetFileName(includeExtension: false));
			b.Add((byte)(p.IsFavorite ? 1 : 0));
			I64(b, p.LastPlayed.Ticks);
			b.Add(p.Player.difficulty);
			I64(b, (long)p.GetPlayTime().TotalSeconds);
			I32(b, p.Player.statLifeMax);
			I32(b, p.Player.statManaMax);
			b.Add(0);
		}
		int nw = Math.Min(Main.WorldList.Count, 0xFFFF);
		U16(b, nw);
		for (int i = 0; i < nw; i++)
		{
			WorldFileData w = Main.WorldList[i];
			Str(b, w.Path);
			Str(b, w.Name);
			// The cropped name needs the mouse font, which the managed host does not load: the client crops it (owed); the raw name is sent.
			Str(b, w.Name);
			Str(b, w.GetFileName(includeExtension: false));
			b.Add((byte)(w.IsFavorite ? 1 : 0));
			I64(b, w.LastPlayed.Ticks);
			I32(b, w.GameMode);
			int flags = (w.IsHardMode ? 1 : 0) | (w.HasCorruption ? 2 : 0) | (w.DefeatedMoonlord ? 4 : 0) | (w.HasValidSeed ? 8 : 0)
				| (w.ZenithWorld ? 16 : 0) | (w.DrunkWorld ? 32 : 0) | (w.ForTheWorthy ? 64 : 0) | (w.NotTheBees ? 128 : 0);
			int flags2 = (w.Anniversary ? 1 : 0) | (w.DontStarve ? 2 : 0) | (w.RemixWorld ? 4 : 0) | (w.NoTrapsWorld ? 8 : 0) | (w.SkyblockWorld ? 16 : 0);
			b.Add((byte)flags);
			b.Add((byte)flags2);
			Str(b, Text(() => w.SeedText));
			Str(b, Text(() => w.GetFullSeedText(allowCropping: false)));
			Str(b, Text(() => w.GetFullSeedText(allowCropping: true)));
			// `WorldSizeName` reads `_worldSizeName`, which is set only for the three size classes (null for the others).
			Str(b, Text(() => w._worldSizeName == null ? null : w.WorldSizeName));
			Str(b, w.CreationTime.ToString("d MMMM yyyy", CultureInfo.InvariantCulture));
			I32(b, w.LoadStatus);
		}
		uint len = (uint)b.Count;
		byte[] frame = new byte[4 + b.Count];
		frame[0] = (byte)len; frame[1] = (byte)(len >> 8); frame[2] = (byte)(len >> 16); frame[3] = (byte)(len >> 24);
		b.CopyTo(frame, 4);
		return frame;
	}

	// A text the host cannot build (a null in the file data, or a font or language the managed host does not load) is empty.
	private static string Text(Func<string> f)
	{
		try
		{
			return f() ?? "";
		}
		catch (NullReferenceException)
		{
			return "";
		}
	}

	private static void U16(List<byte> b, int v)
	{
		b.Add((byte)v);
		b.Add((byte)(v >> 8));
	}

	private static void I32(List<byte> b, int v)
	{
		for (int k = 0; k < 4; k++) b.Add((byte)(v >> (8 * k)));
	}

	private static void I64(List<byte> b, long v)
	{
		for (int k = 0; k < 8; k++) b.Add((byte)(v >> (8 * k)));
	}

	private static void Str(List<byte> b, string s)
	{
		byte[] bytes = Encoding.UTF8.GetBytes(s ?? "");
		int n = Math.Min(bytes.Length, MaxString);
		U16(b, n);
		for (int k = 0; k < n; k++) b.Add(bytes[k]);
	}
}
