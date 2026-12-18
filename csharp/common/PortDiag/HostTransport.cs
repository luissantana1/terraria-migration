using System;
using System.IO;
using System.Net;
using System.Net.Sockets;

namespace Terraria.PortDiag;

// Plan 72, 10a.0 (decision Q1 option (a)): the local transport between the headless managed host and the native client.
// Enabled only when TRS_HOST_PORT names a port (default behaviour unchanged). The host listens on 127.0.0.1 at the first
// tick and waits for the client. Frames are a u32 little-endian length and the payload:
//   down (host to client), one per tick: the snapshot dump bytes, the layout of SIM_SNAPSHOT_DUMP (decode_dump, v59).
//   up (client to host), one per tick after the first: the 80-byte PlayerLocalInput (terraria_rs player.rs): player i32,
//     controls u32, requests u32, light bits u8, command count u8, reserved 2 bytes, four command records of 16 bytes
//     (kind u16, reserved u16, ints i32 x 3).
// Lock-step: the host sends the snapshot at each tick's end, then reads the client's up-frame before the next tick.
// The first tick runs without an up-frame, since the client has no snapshot yet. The up-frame is read and kept (Last);
// the sim does not apply it yet (10a.11 wires the channel). Any I/O error logs once and turns the transport off, so the
// host then free-runs as before.
internal static class HostTransport
{
	internal const int UpPayloadBytes = 80;
	private const int CommandCountOffset = 13;
	private const int MaxFrameBytes = 64 << 20;

	private static bool _init, _failed;
	private static int _port = -1;
	private static TcpListener _listener;
	private static TcpClient _client;
	private static NetworkStream _stream;
	private static long _sent, _received, _commands;
	private static readonly byte[] _last = new byte[UpPayloadBytes];

	// Snapshot frames sent, up-frames read, and command records read from them.
	internal static long Sent => _sent;
	internal static long Received => _received;
	internal static long Commands => _commands;
	// The payload of the last up-frame read (zero before the first one).
	internal static byte[] Last => _last;

	internal static bool Enabled
	{
		get
		{
			if (!_init)
			{
				_init = true;
				string s = Environment.GetEnvironmentVariable("TRS_HOST_PORT");
				if (!string.IsNullOrEmpty(s))
				{
					int p;
					if (int.TryParse(s, out p) && p > 0 && p < 65536) _port = p;
					else Console.WriteLine("[HOST] TRS_HOST_PORT ignored (not a port): " + s);
				}
			}
			return _port > 0 && !_failed;
		}
	}

	// Before a tick's phases (called from SimHost.BeginTick after its On check): the first call opens the listener and
	// waits for the client; later calls read the client's up-frame for the previous tick.
	internal static void BeginTick()
	{
		if (!Enabled) return;
		try
		{
			if (_stream == null) Accept();
			if (_sent == 0) return;
			ReadUp();
		}
		catch (Exception e) { Fail(e); }
	}

	// After the snapshot is published (from SimHost.WriteDump, which builds the dump bytes): one down-frame.
	internal static void SendDump(byte[] bytes)
	{
		if (!Enabled || _stream == null) return;
		try
		{
			byte[] head = new byte[4];
			uint n = (uint)bytes.Length;
			head[0] = (byte)n; head[1] = (byte)(n >> 8); head[2] = (byte)(n >> 16); head[3] = (byte)(n >> 24);
			_stream.Write(head, 0, 4);
			_stream.Write(bytes, 0, bytes.Length);
			_stream.Flush();
			_sent++;
		}
		catch (Exception e) { Fail(e); }
	}

	private static void Accept()
	{
		_listener = new TcpListener(IPAddress.Loopback, _port);
		_listener.Start();
		Console.WriteLine("[HOST] listening on 127.0.0.1:" + _port + ", waiting for the client");
		_client = _listener.AcceptTcpClient();
		_client.NoDelay = true;
		_stream = _client.GetStream();
		Console.WriteLine("[HOST] client connected");
	}

	private static void ReadUp()
	{
		byte[] head = ReadExact(4);
		uint n = (uint)(head[0] | (head[1] << 8) | (head[2] << 16) | (head[3] << 24));
		if (n != UpPayloadBytes || n > MaxFrameBytes) throw new InvalidDataException("up-frame length " + n + ", want " + UpPayloadBytes);
		byte[] payload = ReadExact(UpPayloadBytes);
		int count = payload[CommandCountOffset];
		if (count > 4) throw new InvalidDataException("up-frame command count " + count + ", the channel holds 4");
		Buffer.BlockCopy(payload, 0, _last, 0, UpPayloadBytes);
		_received++;
		_commands += count;
	}

	// Reads exactly n bytes (partial reads are looped; end of stream is an error).
	private static byte[] ReadExact(int n)
	{
		byte[] buf = new byte[n];
		int at = 0;
		while (at < n)
		{
			int got = _stream.Read(buf, at, n - at);
			if (got <= 0) throw new EndOfStreamException("client closed the transport");
			at += got;
		}
		return buf;
	}

	private static void Fail(Exception e)
	{
		_failed = true;
		Console.WriteLine("[HOST] transport off after " + _sent + " snapshots and " + _received + " up-frames: " + e.Message);
		try { _stream?.Dispose(); } catch (Exception) { }
		try { _client?.Close(); } catch (Exception) { }
		try { _listener?.Stop(); } catch (Exception) { }
		_stream = null; _client = null; _listener = null;
	}
}
