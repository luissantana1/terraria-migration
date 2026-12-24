using System;
using System.Collections.Generic;
using System.Reflection;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.IO;

namespace Terraria.PortDiag;

// Plan 72, 10a.12 (no snapshot bump, no command kind, no input bit): the profile actions, a typed up-frame, kind u8 = 0x92, fixed 1024
// bytes (so it is never taken for the 80-byte input frame or the tile request). The client asks the managed host, which keeps the
// `.plr` and `.wld` writers until step 15 (decision Q5), to do what vanilla's menu screens do to the files. Linked scope only; the
// actions run on the main thread in `LinkedLocal.Begin` (before the input of the tick), against the host's own lists.
//
// Layout: 0 kind u8 0x92; 1 action u8; 2 path (u16 length, UTF-8; the file path from the host's own 0x8C list); then text (u16 length,
// UTF-8); the rest is zero. A path that is not in the host's list is ignored (so the client cannot name an arbitrary file).
//
// Actions: 1 select character (`PlayerFileData.SetAsActive`, then the linked player is that character: `Main.SelectPlayer`'s effect),
// 2 favourite character (`ToggleFavorite`), 3 rename character (`PlayerFileData.Rename`: the name, then `Player.SavePlayer`),
// 4 delete character (`Main.ErasePlayer`), 5 save the active character (`Player.SavePlayer`, `.plr` with its `.bak`),
// 6 favourite world (`ToggleFavorite`), 8 delete world (`Main.EraseWorld`: to the recycle bin with its `.bak` files).
// Action 7 (rename world) is refused: `WorldGen.RenameWorld` loads and saves the world it renames, which the served world cannot do.
// A delete of the active character or of the served world is refused. Every list change reloads the lists (MenuListFeed.Reload).
internal static class ProfileActions
{
	internal const byte Kind = 0x92;
	internal const int FrameBytes = 1024;
	internal const int SelectCharacter = 1, FavoriteCharacter = 2, RenameCharacter = 3, DeleteCharacter = 4, SaveCharacter = 5, FavoriteWorld = 6, RenameWorld = 7, DeleteWorld = 8;

	private struct Act { public int Action; public string Path; public string Text; }
	private static readonly Queue<Act> _queue = new Queue<Act>();
	// The result lines of the actions, for the tests (and the console).
	internal static int Done, Refused;
	internal static bool Selected;

	internal static void Enqueue(byte[] f)
	{
		if (f.Length < 6 || f[0] != Kind) return;
		int at = 2;
		string path = ReadStr(f, ref at);
		string text = ReadStr(f, ref at);
		_queue.Enqueue(new Act { Action = f[1], Path = path, Text = text });
	}

	private static string ReadStr(byte[] f, ref int at)
	{
		if (at + 2 > f.Length) return "";
		int n = f[at] | (f[at + 1] << 8);
		at += 2;
		if (at + n > f.Length) { at = f.Length; return ""; }
		string s = Encoding.UTF8.GetString(f, at, n);
		at += n;
		return s;
	}

	/// Runs the queued actions (the main thread, linked scope, `Main.myPlayer` is the linked slot).
	internal static void Drain()
	{
		if (_worldSaved) { _worldSaved = false; MenuListFeed.Reload(); }
		while (_queue.Count > 0)
		{
			Act a = _queue.Dequeue();
			try { Run(a); }
			catch (Exception e) { Refused++; Console.WriteLine("[PROFILE] action " + a.Action + " failed: " + e.GetType().Name + " " + e.Message); }
		}
	}

	private static PlayerFileData FindPlayer(string path)
	{
		int i = FindPlayerIndex(path);
		return i < 0 ? null : Main.PlayerList[i];
	}

	private static int FindPlayerIndex(string path)
	{
		for (int i = 0; i < Main.PlayerList.Count; i++) if (Main.PlayerList[i].Path == path) return i;
		// Plan 75, 15b-3: a character the client made since the list was read.
		Main.LoadPlayers();
		for (int i = 0; i < Main.PlayerList.Count; i++) if (Main.PlayerList[i].Path == path) return i;
		return -1;
	}

	private static int FindWorldIndex(string path)
	{
		for (int i = 0; i < Main.WorldList.Count; i++) if (Main.WorldList[i].Path == path) return i;
		// Plan 74, 15-9b: a world the client made since the list was read.
		Main.LoadWorlds();
		for (int i = 0; i < Main.WorldList.Count; i++) if (Main.WorldList[i].Path == path) return i;
		return -1;
	}

	private static void Refuse(string why)
	{
		Refused++;
		Console.WriteLine("[PROFILE] refused: " + why);
	}

	// Plan 72, 10a.12 close-out 2a: every action writes, renames or deletes under the save folder or at its path, so each one is checked
	// against the write guard first (SaveGuard: the real saves and the sandbox originals are refused unless TRS_ALLOW_REAL_SAVES=1).
	// The action then does nothing (no partial write).
	private static bool GuardPasses(Act a)
	{
		string target = string.IsNullOrEmpty(a.Path) ? (Main.ActivePlayerFileData != null ? Main.ActivePlayerFileData.Path : null) : a.Path;
		return SaveGuard.Check(Main.SavePath) && (target == null || SaveGuard.Check(target));
	}

	private static void Run(Act a)
	{
		if (a.Action != SelectCharacter && !GuardPasses(a)) { Refuse("action " + a.Action + " " + a.Path + " (write guard)"); return; }
		switch (a.Action)
		{
		case SelectCharacter:
		{
			PlayerFileData fd = FindPlayer(a.Path);
			if (fd == null || fd.Player == null || fd.Player.loadStatus != Terraria.ID.StatusID.Ok) { Refuse("select " + a.Path); return; }
			LinkedLocal.AdoptCharacter(fd);
			Selected = true;
			Done++;
			Console.WriteLine("[PROFILE] character selected: " + fd.Name + " (" + fd.Path + ")");
			return;
		}
		case FavoriteCharacter:
		{
			PlayerFileData fd = FindPlayer(a.Path);
			if (fd == null) { Refuse("favourite " + a.Path); return; }
			fd.ToggleFavorite();
			Done++;
			MenuListFeed.Reload();
			Console.WriteLine("[PROFILE] character favourite " + fd.IsFavorite + ": " + fd.Path);
			return;
		}
		case RenameCharacter:
		{
			PlayerFileData fd = FindPlayer(a.Path);
			string name = (a.Text ?? "").Trim();
			if (fd == null || name.Length == 0) { Refuse("rename " + a.Path); return; }
			fd.Rename(name);
			Done++;
			MenuListFeed.Reload();
			Console.WriteLine("[PROFILE] character renamed to " + name + ": " + fd.Path);
			return;
		}
		case DeleteCharacter:
		{
			int i = FindPlayerIndex(a.Path);
			if (i < 0) { Refuse("delete " + a.Path); return; }
			if (Main.ActivePlayerFileData != null && LinkedLocal.CharacterAdopted && Main.ActivePlayerFileData.Path == a.Path) { Refuse("delete of the active character " + a.Path); return; }
			typeof(Main).GetMethod("ErasePlayer", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, new object[] { i });
			Done++;
			MenuListFeed.Reload();
			Console.WriteLine("[PROFILE] character deleted: " + a.Path);
			return;
		}
		case SaveCharacter:
		{
			if (!SaveActive()) Refuse("save: no active character");
			else Done++;
			SaveWorld();
			return;
		}
		case FavoriteWorld:
		{
			int i = FindWorldIndex(a.Path);
			if (i < 0) { Refuse("world favourite " + a.Path); return; }
			Main.WorldList[i].ToggleFavorite();
			Done++;
			MenuListFeed.Reload();
			Console.WriteLine("[PROFILE] world favourite " + Main.WorldList[i].IsFavorite + ": " + a.Path);
			return;
		}
		case DeleteWorld:
		{
			int i = FindWorldIndex(a.Path);
			if (i < 0) { Refuse("world delete " + a.Path); return; }
			if (Main.ActiveWorldFileData != null && Main.ActiveWorldFileData.Path == a.Path) { Refuse("delete of the served world " + a.Path); return; }
			typeof(Main).GetMethod("EraseWorld", BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, new object[] { i });
			Done++;
			MenuListFeed.Reload();
			Console.WriteLine("[PROFILE] world deleted: " + a.Path);
			return;
		}
		default:
			Refuse("action " + a.Action + (a.Action == RenameWorld ? " (rename world: the served world cannot be reloaded)" : ""));
			return;
		}
	}

	/// The save on death (`WorldGen.saveToonWhilePlaying` in `Player.KillMe`).
	internal static void SaveOnDeath()
	{
		try { if (GuardPasses(new Act { Action = SaveCharacter, Path = "", Text = "" })) SaveActive(); else Refuse("save on death (write guard)"); }
		catch (Exception e) { Console.WriteLine("[PROFILE] save on death failed: " + e.GetType().Name + " " + e.Message); }
	}

	private static System.Threading.Thread _worldSave;
	private static volatile bool _worldSaved;

	/// The world is saved with the character, as vanilla's autosave and Save and Quit do (`WorldGen.saveAndPlay`: the times of this moment, the
	/// file written by a thread). The client says when (its AutoSave setting); the server's own autosave stays off (`LinkedLocal.Begin`).
	private static void SaveWorld()
	{
		if (!SaveGuard.Check(Main.worldPathName)) { Refuse("world save " + Main.worldPathName + " (write guard)"); return; }
		FinishWorldSave();
		WorldFile.SetTempToOngoing();
		_worldSave = new System.Threading.Thread(() =>
		{
			var clock = System.Diagnostics.Stopwatch.StartNew();
			try
			{
				WorldFile.SaveWorld(resetTime: false, useTemps: true);
				Console.WriteLine("[PROFILE] world saved: " + Main.worldPathName + " in " + clock.ElapsedMilliseconds + " ms");
				_worldSaved = true;
			}
			catch (Exception e) { Console.WriteLine("[PROFILE] WORLD NOT SAVED: " + e.GetType().Name + " " + e.Message); }
		});
		_worldSave.Start();
	}

	/// Waits for a world that is being written (before the process ends).
	internal static void FinishWorldSave()
	{
		_worldSave?.Join();
		_worldSave = null;
	}

	/// Saves the linked character (the active file) as vanilla's autosave does: `Player.SavePlayer(ActivePlayerFileData)`.
	internal static bool SaveActive()
	{
		PlayerFileData fd = Main.ActivePlayerFileData;
		if (fd == null || fd.Player == null || !LinkedLocal.CharacterAdopted) return false;
		Player.SavePlayer(fd, skipMapSave: true);
		Console.WriteLine("[PROFILE] character saved: " + fd.Name + " (" + fd.Path + ")");
		return true;
	}
}
