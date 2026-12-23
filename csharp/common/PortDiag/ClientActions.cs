using System;
using System.Collections.Generic;
using System.Reflection;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria.Chat;
using Terraria.GameContent.UI.Chat;
using Terraria.Localization;
using Terraria.UI.Chat;

namespace Terraria.PortDiag;

// Plan 72, 10b-13 (user decision 2026-12-23, no snapshot bump): the client action frame, an up-frame of `ProfileActions.FrameBytes` bytes with
// kind u8 = 0x93, applied at the start of the linked tick (before the command records of the same input frame).
//   action 1, chat: text (u16 length at 2, UTF-8). Runs `Main.DoUpdate_HandleChat`'s send as in single player.
//   action 2, clothes window: facts u8 at 2 (1 a colour: index u8 at 3 and R, G, B at 4-6; 2 `CycleClothingStyle`; 4 `CycleVoiceStyle(1)`;
//   8 the voice pitch f32 at 8). Vanilla writes the player while the window is open; Cancel (command kind 18) restores the values.
internal static class ClientActions
{
	internal const byte Kind = 0x93;
	private const int Chat = 1, Clothes = 2;
	private static readonly Queue<byte[]> _queue = new Queue<byte[]>();
	private static readonly MethodInfo CycleClothing = typeof(Main).GetMethod("CycleClothingStyle", BindingFlags.NonPublic | BindingFlags.Static);

	internal static void Enqueue(byte[] f) { _queue.Enqueue(f); }

	internal static void Drain(Player p)
	{
		while (_queue.Count > 0)
		{
			byte[] f = _queue.Dequeue();
			try
			{
				if (f[1] == Chat) Say(ReadText(f));
				else if (f[1] == Clothes) ApplyClothes(p, f);
			}
			catch (Exception e) { Console.WriteLine("[CLIENT-ACTION] action " + f[1] + " failed: " + e); }
		}
	}

	private static string ReadText(byte[] f)
	{
		int n = f[2] | (f[3] << 8);
		return n > f.Length - 4 ? "" : Encoding.UTF8.GetString(f, 4, n);
	}

	/// The send of `Main.DoUpdate_HandleChat` (18554-18564) with `netMode` 0, which the commands (/emoji, /rps, /p) read.
	internal static void Say(string text)
	{
		if (text == "") return;
		int netMode = Main.netMode;
		Main.netMode = 0;
		try
		{
			if (ChatManager.DebugCommands.Process((byte)Main.myPlayer, text)) return;
			ChatMessage message = ChatManager.Commands.CreateOutgoingMessage(text);
			ChatManager.Commands.ProcessIncomingMessage(message, Main.myPlayer);
		}
		finally { Main.netMode = netMode; }
	}

	/// `ChatHelper.DisplayMessage` for the linked player (a dedicated server has no fonts: the overhead text stays unmeasured).
	internal static void Display(NetworkText text, Color color, byte author)
	{
		string line = text.ToString();
		if (author < byte.MaxValue)
		{
			Player a = Main.player[author];
			a.chatOverhead.chatText = line;
			a.chatOverhead.timeLeft = Main.PlayerOverheadChatMessageDisplayTime;
			a.chatOverhead.color = color;
			line = NameTagHandler.GenerateTag(a.name) + " " + line;
		}
		Main.NewTextMultiline(line, force: false, color);
	}

	private static void ApplyClothes(Player p, byte[] f)
	{
		if (!Main.clothesWindow) return;
		int facts = f[2];
		if ((facts & 1) != 0)
		{
			var c = new Color(f[4], f[5], f[6]);
			switch (f[3])
			{
				case 0: p.shirtColor = c; break;
				case 1: p.underShirtColor = c; break;
				case 2: p.pantsColor = c; break;
				case 3: p.shoeColor = c; break;
				case 4: p.eyeColor = c; break;
				case 5: p.skinColor = c; break;
			}
		}
		if ((facts & 2) != 0) CycleClothing.Invoke(null, new object[] { p });
		if ((facts & 4) != 0) Main.CycleVoiceStyle(p, 1);
		if ((facts & 8) != 0)
		{
			float pitch = BitConverter.ToSingle(f, 8);
			if (pitch >= -1f && pitch <= 1f) p.voicePitchOffset = pitch;
		}
	}
}
