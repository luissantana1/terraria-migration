using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Threading;

namespace Terraria.PortDiag;

// Plan 72, 10a.0 (decision Q1 option (a)): the local transport between the headless managed host and the native client.
// Enabled only when TRS_HOST_PORT names a port (default behaviour unchanged). The host listens on 127.0.0.1 at the first
// tick and waits for the client. Frames are a u32 little-endian length and the payload:
//   down (host to client), one per tick: an 8-byte header, then the snapshot dump bytes, the layout of SIM_SNAPSHOT_DUMP
//     (decode_dump, v59). The header is the host's sim tick (u64 little-endian, SimHost.Tick: Main.GameUpdateCount at the
//     tick's start). Added at 10a.1; the dump itself is unchanged (snapshot v59 is not bumped).
//   up (client to host), one per tick after the first: the 80-byte PlayerLocalInput (terraria_rs player.rs): player i32,
//     controls u32, requests u32, light bits u8, command count u8, reserved 2 bytes, four command records of 16 bytes
//     (kind u16, reserved u16, ints i32 x 3).
// Lock-step: the host sends the snapshot at each tick's end, then reads the client's up-frame before the next tick.
// The first tick runs without an up-frame, since the client has no snapshot yet. The up-frame is read and kept (Last);
// the sim does not apply it yet (10a.11 wires the channel).
//
// Failure (10a.0 live test): every wait is bounded by TRS_HOST_TIMEOUT_MS (default 10000): the accept, each up-frame read
// and each send. On a timeout or a lost client the host logs one line to stderr and EXITS (Environment.Exit, code 3 for a
// timeout, 4 for a lost client, 5 for a listener error, 6 for a bad up-frame). It never free-runs.
//
// Timing (10a.1): per tick, the sim span (SimHost.BeginTick to EndTick: the tick body, excluding the up-frame wait), the
// dump build (WriteDump start to the send), the send, and the up-frame wait are timed separately, with the GC collection
// counts. The host's cycle is sim (BeginTick wait to EndTick), end (EndTick before the send), build, send, and the gap (the
// host's own work from the send to the next BeginTick). Mean, max and p99 are printed to stderr every 100 ticks and at
// exit. TRS_HOST_TICKLOG=<path> (off by default) also appends one CSV line per tick
// (tick,sim_ms,end_ms,build_ms,send_ms,gap_ms,wait_ms,gc0,gc1,gc2) so the client's per-step times can be read beside the
// host's, tick by tick.
internal static class HostTransport
{
	internal const int UpPayloadBytes = 80;
	internal const int TickHeaderBytes = 8;
	private const int CommandCountOffset = 13;
	private const int MaxFrameBytes = 64 << 20;
	private const int DefaultTimeoutMs = 10000;
	private const int ReportEvery = 100;
	internal const int ExitTimeout = 3, ExitLost = 4, ExitListen = 5, ExitProtocol = 6;

	private static bool _init, _hooked, _finalDone;
	private static int _port = -1;
	private static int _timeoutMs = DefaultTimeoutMs;
	private static TcpListener _listener;
	private static TcpClient _client;
	private static NetworkStream _stream;
	private static long _sent, _received, _commands;
	private static readonly byte[] _last = new byte[UpPayloadBytes];
	private static long _buildStart, _simStart, _endStart, _sendEnd;
	private static double _lastEnd, _lastGap, _gapSum, _gapMax;
	private static double _buildSum, _buildMax, _sendSum, _sendMax, _waitSum, _waitMax;
	private static double _lastSim, _lastBuild, _lastSend, _lastWait;
	private static double _simSum, _simMax;
	private static readonly List<double> _simMs = new List<double>();
	private static StreamWriter _tickLog;
	private static bool _tickLogTried;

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
				string t = Environment.GetEnvironmentVariable("TRS_HOST_TIMEOUT_MS");
				if (!string.IsNullOrEmpty(t))
				{
					int v;
					if (int.TryParse(t, out v) && v > 0) _timeoutMs = v;
					else Console.Error.WriteLine("[HOST] TRS_HOST_TIMEOUT_MS ignored (not a positive number): " + t);
				}
			}
			return _port > 0;
		}
	}

	// Plan 72, 10a.1 pacing follow-up (user decision "Client sets 60 Hz"): with the transport on, DedServ does not sleep
	// for server pacing (the generated Main.DedServ reads this through tools/rewriter --mode dedserv-pace); the tick gate
	// waits for the client's up-frame instead, and the client paces the frame rate. Read once (the Enabled gate caches).
	internal static bool SkipServerPacing => Enabled;

	// Called first thing in the dump build (SimHost.WriteDump): starts the build clock for this tick.
	internal static void BuildBegin()
	{
		if (Enabled) _buildStart = Stopwatch.GetTimestamp();
	}

	// Before a tick's phases (called from SimHost.BeginTick after its On check): the first call opens the listener and
	// waits for the client; later calls read the client's up-frame for the previous tick. The sim span starts after the wait.
	internal static void BeginTick()
	{
		if (!Enabled) return;
		// The gap: the host's own work between the last send and this tick (the rest of Main.DoUpdate, the server loop's pacing).
		if (_sendEnd != 0)
		{
			_lastGap = Ms(_sendEnd);
			_sendEnd = 0;
			_gapSum += _lastGap;
			if (_lastGap > _gapMax) _gapMax = _lastGap;
		}
		if (_stream == null) Accept();
		if (_sent == 0)
		{
			_simStart = Stopwatch.GetTimestamp();
			return;
		}
		long t = Stopwatch.GetTimestamp();
		ReadUp();
		double w = Ms(t);
		_waitSum += w;
		if (w > _waitMax) _waitMax = w;
		_lastWait = w;
		_simStart = Stopwatch.GetTimestamp();
	}

	// At the start of SimHost.EndTick (the tick body is over): the sim span is from BeginTick's wait to here.
	internal static void SimEnd()
	{
		if (!Enabled || _simStart == 0) return;
		double sim = Ms(_simStart);
		_simStart = 0;
		_endStart = Stopwatch.GetTimestamp();
		_lastSim = sim;
		_simSum += sim;
		if (sim > _simMax) _simMax = sim;
		_simMs.Add(sim);
	}

	// After the snapshot is built (from SimHost.WriteDump): one down-frame carrying the sim tick, then the dump bytes.
	// The build time is from BuildBegin to here.
	internal static void SendDump(byte[] bytes, ulong tick)
	{
		if (!Enabled || _stream == null) return;
		double build = Ms(_buildStart);
		_buildSum += build;
		if (build > _buildMax) _buildMax = build;
		_lastBuild = build;

		long t = Stopwatch.GetTimestamp();
		try
		{
			uint total = (uint)(TickHeaderBytes + bytes.Length);
			byte[] head = new byte[4 + TickHeaderBytes];
			head[0] = (byte)total; head[1] = (byte)(total >> 8); head[2] = (byte)(total >> 16); head[3] = (byte)(total >> 24);
			for (int i = 0; i < TickHeaderBytes; i++) head[4 + i] = (byte)(tick >> (8 * i));
			_stream.Write(head, 0, head.Length);
			_stream.Write(bytes, 0, bytes.Length);
			_stream.Flush();
		}
		catch (Exception e)
		{
			Die(IsTimeout(e) ? ExitTimeout : ExitLost, "sending a snapshot to the client failed: " + e.Message);
			return;
		}
		double send = Ms(t);
		_sendSum += send;
		if (send > _sendMax) _sendMax = send;
		_lastSend = send;
		_lastEnd = _endStart != 0 ? Ms(_endStart) : 0;
		_endStart = 0;
		_sendEnd = Stopwatch.GetTimestamp();
		_sent++;
		LogTick(tick);
		if (_sent % ReportEvery == 0) Report("every " + ReportEvery + " ticks");
	}

	private static void LogTick(ulong tick)
	{
		if (!_tickLogTried)
		{
			_tickLogTried = true;
			string path = Environment.GetEnvironmentVariable("TRS_HOST_TICKLOG");
			if (!string.IsNullOrEmpty(path))
			{
				try
				{
					_tickLog = new StreamWriter(path, false) { AutoFlush = true };
					_tickLog.WriteLine("tick,sim_ms,end_ms,build_ms,send_ms,gap_ms,wait_ms,gc0,gc1,gc2");
				}
				catch (Exception e)
				{
					Console.Error.WriteLine("[HOST] TRS_HOST_TICKLOG ignored: " + e.Message);
				}
			}
		}
		if (_tickLog == null) return;
		_tickLog.WriteLine(tick + "," + _lastSim.ToString("F3") + "," + _lastEnd.ToString("F3") + "," + _lastBuild.ToString("F3") + "," + _lastSend.ToString("F3") + ","
			+ _lastGap.ToString("F3") + "," + _lastWait.ToString("F3") + "," + GC.CollectionCount(0) + "," + GC.CollectionCount(1) + "," + GC.CollectionCount(2));
	}

	private static double Ms(long from)
	{
		return (Stopwatch.GetTimestamp() - from) * 1000.0 / Stopwatch.Frequency;
	}

	private static void Accept()
	{
		try
		{
			_listener = new TcpListener(IPAddress.Loopback, _port);
			_listener.Start();
		}
		catch (Exception e)
		{
			Die(ExitListen, "cannot listen on 127.0.0.1:" + _port + ": " + e.Message);
			return;
		}
		Console.WriteLine("[HOST] listening on 127.0.0.1:" + _port + ", waiting for the client (timeout " + _timeoutMs + " ms)");
		long deadline = Stopwatch.GetTimestamp() + Stopwatch.Frequency * _timeoutMs / 1000;
		while (!_listener.Pending())
		{
			if (Stopwatch.GetTimestamp() > deadline)
			{
				Die(ExitTimeout, "no client connected within " + _timeoutMs + " ms");
				return;
			}
			Thread.Sleep(5);
		}
		try
		{
			_client = _listener.AcceptTcpClient();
			_client.NoDelay = true;
			_stream = _client.GetStream();
			_stream.ReadTimeout = _timeoutMs;
			_stream.WriteTimeout = _timeoutMs;
		}
		catch (Exception e)
		{
			Die(ExitLost, "accepting the client failed: " + e.Message);
			return;
		}
		Console.WriteLine("[HOST] client connected");
		if (!_hooked)
		{
			_hooked = true;
			AppDomain.CurrentDomain.ProcessExit += (sender, e) => FinalReport();
		}
	}

	private static void ReadUp()
	{
		byte[] head = ReadExact(4);
		uint n = (uint)(head[0] | (head[1] << 8) | (head[2] << 16) | (head[3] << 24));
		if (n != UpPayloadBytes || n > MaxFrameBytes)
		{
			Die(ExitProtocol, "up-frame length " + n + ", want " + UpPayloadBytes);
			return;
		}
		byte[] payload = ReadExact(UpPayloadBytes);
		int count = payload[CommandCountOffset];
		if (count > 4)
		{
			Die(ExitProtocol, "up-frame command count " + count + ", the channel holds 4");
			return;
		}
		Buffer.BlockCopy(payload, 0, _last, 0, UpPayloadBytes);
		_received++;
		_commands += count;
	}

	// Reads exactly n bytes (partial reads are looped). A timeout or a closed or failed client ends the host.
	private static byte[] ReadExact(int n)
	{
		byte[] buf = new byte[n];
		int at = 0;
		while (at < n)
		{
			int got;
			try
			{
				got = _stream.Read(buf, at, n - at);
			}
			catch (Exception e)
			{
				Die(IsTimeout(e) ? ExitTimeout : ExitLost,
					IsTimeout(e) ? "no up-frame from the client within " + _timeoutMs + " ms (after " + _sent + " snapshots)"
					             : "client connection failed after " + _sent + " snapshots: " + e.Message);
				return buf;
			}
			if (got <= 0)
			{
				Die(ExitLost, "client closed the transport after " + _sent + " snapshots");
				return buf;
			}
			at += got;
		}
		return buf;
	}

	private static bool IsTimeout(Exception e)
	{
		for (Exception x = e; x != null; x = x.InnerException)
		{
			SocketException se = x as SocketException;
			if (se != null && (se.SocketErrorCode == SocketError.TimedOut || se.SocketErrorCode == SocketError.WouldBlock)) return true;
		}
		return e.Message.IndexOf("timed out", StringComparison.OrdinalIgnoreCase) >= 0
			|| e.Message.IndexOf("temporarily unavailable", StringComparison.OrdinalIgnoreCase) >= 0;
	}

	// The p99 of the sim spans so far (nearest rank); 0 with none.
	private static double P99()
	{
		if (_simMs.Count == 0) return 0;
		double[] a = _simMs.ToArray();
		Array.Sort(a);
		int k = (int)Math.Ceiling(0.99 * a.Length) - 1;
		return a[Math.Max(0, Math.Min(a.Length - 1, k))];
	}

	// Cumulative timing so far, to stderr.
	private static void Report(string when)
	{
		if (_sent == 0) return;
		Console.Error.WriteLine("[HOST] timing (" + when + ") ticks " + _sent
			+ ": sim tick mean " + (_simMs.Count > 0 ? _simSum / _simMs.Count : 0).ToString("F3") + " ms max " + _simMax.ToString("F3")
			+ " ms p99 " + P99().ToString("F3") + " ms (" + _simMs.Count + " spans)"
			+ "; dump build mean " + (_buildSum / _sent).ToString("F3") + " ms max " + _buildMax.ToString("F3")
			+ " ms; send mean " + (_sendSum / _sent).ToString("F3") + " ms max " + _sendMax.ToString("F3")
			+ " ms; up-frame wait mean " + (_received > 0 ? _waitSum / _received : 0).ToString("F3")
			+ " ms max " + _waitMax.ToString("F3") + " ms; gap (host, send to next tick) mean " + (_sent > 0 ? _gapSum / _sent : 0).ToString("F3") + " max " + _gapMax.ToString("F3")
			+ " ms; GC collections gen0 " + GC.CollectionCount(0)
			+ " gen1 " + GC.CollectionCount(1) + " gen2 " + GC.CollectionCount(2));
	}

	private static void FinalReport()
	{
		if (_finalDone) return;
		_finalDone = true;
		Report("final");
		try { _tickLog?.Flush(); } catch (Exception) { }
	}

	// Ends the host: one reason line to stderr, the final timing, the sockets closed, then the process exits.
	private static void Die(int code, string reason)
	{
		Console.Error.WriteLine("[HOST] exiting (code " + code + "): " + reason);
		FinalReport();
		try { _stream?.Dispose(); } catch (Exception) { }
		try { _client?.Close(); } catch (Exception) { }
		try { _listener?.Stop(); } catch (Exception) { }
		_stream = null; _client = null; _listener = null;
		Environment.Exit(code);
	}
}
