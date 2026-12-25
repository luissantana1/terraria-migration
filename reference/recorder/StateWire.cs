// Plan 76, 13-2: a connection that goes nowhere. DIR/sent.bin holds every packet vanilla sends in a scene (tools/play-ticks.sh, MODE 1 and 2), and
// STATE_PACKETS=FILE lets the packets of another scene arrive (PARTS=receive); it is copied to DIR/received.bin.
// A packet: line of calls.txt, who it is for (256: the server), length, the bytes (little endian; the bytes begin with vanilla's own length).
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using Terraria.Localization;
using Terraria.Net;
using Terraria.Net.Sockets;

namespace Terraria.PortDiag;

internal static class StateWire
{
	private sealed class Nowhere : RemoteAddress
	{
		public override string GetIdentifier() => "nowhere";
		public override string GetFriendlyName() => "nowhere";
		public override bool IsLocalHost() => false;
	}
	private sealed class Socket : ISocket
	{
		public int To;
		public void Close() { }
		public bool IsConnected() => true;
		public void Connect(RemoteAddress address) { }
		public void AsyncSend(byte[] data, int offset, int size, SocketSendCallback callback, object state = null)
		{
			byte[] b = new byte[size]; Array.Copy(data, offset, b, 0, size); Out.Add((To, b));
			callback?.Invoke(state);
		}
		public void AsyncReceive(byte[] data, int offset, int size, SocketReceiveCallback callback, object state = null) { }
		public bool IsDataAvailable() => false;
		public bool StartListening(SocketConnectionAccepted callback) => false;
		public void StopListening() { }
		public RemoteAddress GetRemoteAddress() => new Nowhere();
	}

	private static readonly List<(int to, byte[] bytes)> Out = new List<(int, byte[])>();
	private static BinaryWriter _sent;
	private static readonly List<byte[]> In = new List<byte[]>();
	/// The packets of one call of the other recording.
	internal static readonly List<(int first, int count)> Batches = new List<(int, int)>();

	internal static void Begin(string dir)
	{
		int mode = Main.netMode;
		if (mode == 0) return;
		_sent = new BinaryWriter(File.Create(Path.Combine(dir, "sent.bin")));
		// `Netplay.InnerClientLoop` makes it before the first part of the world arrives.
		if (mode == 1) { Main.sectionManager = new WorldSections(Main.maxTilesX / 200, Main.maxTilesY / 150); Main.sectionManager.SetAllSectionsLoaded(); }
		if (mode == 2)
			// The player of the scene, and one who has joined but knows no part of the world.
			for (int k = 0; k < 2; k++) { var c = Netplay.Clients[k]; c.IsActive = true; c.State = 10; c.Socket = new Socket { To = k }; NetMessage.buffer[k].broadcast = true; }
		else
		{
			// The program has the flag of a server, so vanilla looks for the server's connection behind the players'.
			var all = Netplay.Clients; Array.Resize(ref all, 257); all[256] = new RemoteClient { Id = 256, Socket = new Socket { To = 256 } };
			typeof(Netplay).GetField("Clients").SetValue(null, all);
			Netplay.Connection.Socket = new Socket { To = 256 }; Netplay.Connection.State = 10; Netplay.Connection.IsActive = true;
		}
		if (Environment.GetEnvironmentVariable("STATE_PACKETS") is not { Length: > 0 } file) return;
		// A server hears its player, a client the server.
		File.Copy(file, Path.Combine(dir, "received.bin"), true);
		int from = mode == 2 ? 256 : 0, at = -1; byte[] f = File.ReadAllBytes(file);
		for (int k = 0; k < f.Length;)
		{
			int line = BitConverter.ToInt32(f, k), to = BitConverter.ToInt32(f, k + 4), n = BitConverter.ToInt32(f, k + 8);
			if (to == from)
			{
				if (line != at) { Batches.Add((In.Count, 0)); at = line; }
				In.Add(f.Skip(k + 12).Take(n).ToArray()); Batches[Batches.Count - 1] = (Batches[Batches.Count - 1].first, Batches[Batches.Count - 1].count + 1);
			}
			k += 12 + n;
		}
	}

	/// One call of `SendData`; the numbers come from the seed, the same here and in game_play_check.
	internal static void Message(int type, int seed, int shape, int text)
	{
		if (type == 1000) { NetMessage.SyncConnectedPlayer(1); return; }
		if (type == 1001) { NetMessage.greetPlayer(1); return; }
		if (type == 1002) { NetMessage.SyncDisconnectedPlayer(1); return; }
		uint r = (uint)seed; int Next(int n) { r = r * 1664525 + 1013904223; return (int)((r >> 8) % (uint)n); }
		Player p = Main.player[0]; int x = (int)p.Center.X / 16 + Next(21) - 10, y = (int)p.Center.Y / 16 + Next(15) - 7;
		NetworkText t = text == 0 ? null : text == 1 ? NetworkText.FromLiteral("hello") : text == 2 ? NetworkText.FromKey("LegacyMultiplayer.19", p.name) : NetworkText.FromFormattable("{0} at {1}", p.name, Lang.mp[9].ToNetworkText());
		int to = Main.netMode == 2 ? Next(3) - 1 : -1, but = Next(3) - 1; int a, b, c, d;
		switch (shape)
		{
			case 0: a = 0; b = Next(3); c = Next(3); d = Next(3); break;
			case 1: a = Next(6); b = Next(60); c = Next(200); d = Next(20); break;
			case 2: a = x; b = y; c = 1 + Next(4); d = 1 + Next(4); break;
			case 3: a = Next(8); b = x; c = y; d = Next(12); break;
			default: a = Next(100000) - 50000; b = Next(100000) - 50000; c = Next(1000) - 500; d = Next(1000) - 500; break;
		}
		int e = Next(5), f = Next(4), h = Next(3);
		if (type == 10) { a = Math.Max(0, x - 100); b = Math.Max(0, y - 75); c = 200; d = 150; }
		NetMessage.SendData(type, to, but, t, a, b, c, d, e, f, h);
	}

	internal static void Sent(int line)
	{
		if (_sent == null) return;
		foreach (var p in Out) { _sent.Write(line); _sent.Write(p.to); _sent.Write(p.bytes.Length); _sent.Write(p.bytes); }
		Out.Clear(); _sent.Flush();
	}

	/// `NetMessage.CheckBytes`: a message that throws is dropped where it stopped. Gives the messages that did.
	internal static string Arrive(int first, int count)
	{
		MessageBuffer b = NetMessage.buffer[Main.netMode == 2 ? 0 : 256]; string threw = "";
		for (int k = first; k < first + count; k++)
		{
			byte[] m = In[k]; Array.Copy(m, b.readBuffer, m.Length); b.ResetReader();
			// Only the net modules ask for the flag.
			bool server = Main.dedServ; if (m[2] == 82) Main.dedServ = Main.netMode == 2;
			try { b.GetData(2, m.Length - 2, out _); }
			// The chat of the original has no window here: a line that arrives has nowhere to be shown.
			catch (NullReferenceException) when (Main.netMode == 1 && m[2] == 82 && m[3] == 1) { }
			catch (Exception e) { threw += "," + (k - first); if (Environment.GetEnvironmentVariable("STATE_TRACE") is { Length: > 0 }) Console.WriteLine($"[SCENE] {StateScene.Lines.Count}: message {m[2]}: {e}"); }
			finally { Main.dedServ = server; }
		}
		return threw == "" ? "" : " dropped=" + threw.Substring(1);
	}
}
